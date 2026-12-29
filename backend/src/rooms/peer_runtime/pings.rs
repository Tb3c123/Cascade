//! API cục bộ cho `@ping` nhắm máy này: xem hộp và "Để máy này tự làm".
use super::job::{self, Record, RunOpts, Started, Task};
use super::ping_store::{self, PeerPing};
use super::poller::url;
use super::watch::{self, Link};
use super::{http, room_of};
use crate::api::rooms::input::{new_id, Input};
use crate::auth::middleware::AuthSession;
use crate::db::rooms::JoinedRoom;
use crate::error::AppError;
use crate::rooms::git_target::{directive, local_origin, GitTarget, Seen};
use crate::rooms::image_note;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct PingReq {
    /// Tin + Git Target người dùng đang xem; thiếu (giao diện cũ) thì không so.
    seen: Option<Seen>,
    #[serde(flatten)]
    opts: RunOpts,
}

pub async fn list(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    let items = st.db.run(ping_store::open).await?;
    Ok(Json(json!({ "items": items })))
}

/// Trả `false` khi Host chưa trả lời được (mất mạng, lỗi 5xx) nên còn đáng thử lại.
async fn host_status(room: &JoinedRoom, msg_id: &str, status: &str) -> bool {
    let Ok(target) = url(room, &format!("messages/{msg_id}/status")) else { return true };
    match http::patch(&target, &room.peer_token, json!({ "ping_status": status })).await {
        Ok((code, _)) => code < 500,
        Err(e) => {
            tracing::debug!("Không cập nhật được trạng thái ping: {e}");
            false
        }
    }
}

/// Mở lại trên Host các ping mà lượt chạy đã mất khi máy khởi động lại; chưa gửi được thì giữ để thử vòng sau.
pub(super) async fn release_stale(st: &AppState, stale: &mut Vec<(String, String)>) {
    for (joined_id, msg_id) in std::mem::take(stale) {
        let id = msg_id.clone();
        // Người dùng đã bấm chạy lại thì không lùi trạng thái nữa.
        if st.db.run(move |c| ping_store::status(c, &id)).await.is_ok_and(|s| s == "working") {
            continue;
        }
        let Ok(room) = room_of(st, &joined_id).await else { continue };
        if !host_status(&room, &msg_id, "acked").await {
            stale.push((joined_id, msg_id));
        }
    }
}

/// Trả kèm kênh của tin trên Host (rỗng nếu Host không trả đúng tin này).
async fn launch(st: &AppState, room: &JoinedRoom, ping: &PeerPing, req: PingReq) -> Result<(Started, String), AppError> {
    let mut opts = req.opts;
    opts.workspace_id = opts.workspace_id.filter(|w| !w.is_empty()).or_else(|| room.local_workspace_id.clone());
    let (cli, mode) = opts.check(st, "edit").await?;
    // Đọc lại đúng tin này: được cả Git hiện tại của phòng lẫn trạng thái mới nhất trên Host.
    let tail = format!("messages?after_seq={}&limit=1", ping.seq - 1);
    let (status, body) = http::call(&url(room, &tail)?, &room.peer_token, None).await?;
    if status != 200 {
        return Err(http::host_error(status, &body));
    }
    let fresh = &body["messages"][0];
    if fresh["id"] == ping.msg_id.as_str() && fresh["ping_status"] == "replied" {
        let id = ping.msg_id.clone();
        st.db.run(move |c| ping_store::set_status(c, &id, "replied")).await?;
        return Err(ping_store::busy("replied"));
    }
    let git = GitTarget::deserialize(&body["git"]).unwrap_or_default();
    let hash = git.content_hash("ping", &room.room_id, &ping.msg_id, "", &ping.body, "");
    if req.seen.is_some_and(|s| s.content_hash("ping", &room.room_id, &ping.msg_id) != hash) {
        return Err(AppError::Conflict("Nội dung tin hoặc Git của phòng đã thay đổi, hãy tải lại rồi chạy.".into()));
    }
    let origin = local_origin(st, opts.workspace_id.as_deref()).await;
    // Chỉ tin số ảnh và kênh khi Host trả đúng tin này.
    let same = fresh["id"] == ping.msg_id.as_str();
    let images = fresh["attachments"].as_array().filter(|_| same).map_or(0, Vec::len);
    let channel = fresh["channel_id"].as_str().filter(|_| same).unwrap_or("").to_string();
    let prompt = format!(
        "[Ping phòng {}] {} nhắn cho máy này:\n\n{}{}{}\n\nLàm xong thì tóm tắt ngắn.",
        ping.room_name, ping.sender_name, ping.body, image_note(images), directive(&git, &room.room_id, &format!("ping-{}", ping.seq), &origin)
    );
    let title = format!("[Ping] {}", ping.body.lines().next().unwrap_or(""));
    // Mỗi lần thử một mã riêng, không đè dòng của lần chạy trước.
    let record = Record { key: new_id("pa")?, room_ref: room.room_id.clone(), content_hash: hash, agent_id: String::new() };
    let task = Task { title, workspace_id: opts.workspace_id, cli, mode, remote: true, ping: true, base: git.git_base_branch, ..Task::default() };
    Ok((job::start(st, task, record, prompt).await?, channel))
}

/// Chạy xong thì rep vào kênh; lỗi thì để ping mở lại cho người dùng thử tiếp.
async fn settle(st: AppState, room: JoinedRoom, msg_id: String, channel: String, run: Started) {
    let done = watch::drive(st.clone(), Link { base: String::new(), token: String::new(), run }).await;
    let mut body = json!({
        "channel_id": channel, "body": watch::headline("Ping", &done), "branch": done.branch, "commit_sha": done.commit_sha,
        "kind": "ai",
    });
    if done.completed {
        body["reply_to_id"] = json!(msg_id);
    }
    let Ok(target) = url(&room, "messages") else { return };
    let replied = watch::deliver(&target, &room.peer_token, body).await && done.completed;
    let status = if replied { "replied" } else { "acked" };
    if !replied {
        host_status(&room, &msg_id, status).await;
    }
    if let Err(e) = st.db.run(move |c| ping_store::set_status(c, &msg_id, status)).await {
        tracing::warn!("Không lưu được trạng thái ping: {e}");
    }
}

pub async fn run(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(msg_id): Path<String>,
    Input(req): Input<PingReq>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let id = msg_id.clone();
    let ping = st.db.run(move |c| ping_store::take(c, &id)).await?;
    let started = async {
        let room = room_of(&st, &ping.joined_room_id).await?;
        let (run, channel) = launch(&st, &room, &ping, req).await?;
        Ok::<_, AppError>((room, run, channel))
    }
    .await;
    match started {
        Ok((room, run, channel)) => {
            host_status(&room, &msg_id, "working").await;
            let out = json!({ "thread_id": run.thread_id, "run_id": run.run_id, "branch": run.branch });
            tokio::spawn(settle(st, room, msg_id, channel, run));
            Ok((StatusCode::CREATED, Json(out)))
        }
        Err(e) => {
            st.db.run(move |c| ping_store::set_status(c, &msg_id, "acked")).await?;
            Err(e)
        }
    }
}
