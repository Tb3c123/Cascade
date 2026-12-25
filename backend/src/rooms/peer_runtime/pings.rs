//! API cục bộ cho `@ping` nhắm máy này: xem hộp và "Để máy này tự làm".
use super::job::{self, RunOpts, Started, Task};
use super::ping_store::{self, PeerPing};
use super::poller::url;
use super::watch::{self, Link};
use super::{http, room_of};
use crate::api::rooms::input::Input;
use crate::auth::middleware::AuthSession;
use crate::db::rooms::JoinedRoom;
use crate::error::AppError;
use crate::rooms::git_target::{directive, local_origin, GitTarget};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

pub async fn list(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    let items = st.db.run(ping_store::open).await?;
    Ok(Json(json!({ "items": items })))
}

async fn host_status(room: &JoinedRoom, msg_id: &str, status: &str) {
    let Ok(target) = url(room, &format!("messages/{msg_id}/status")) else { return };
    if let Err(e) = http::patch(&target, &room.peer_token, json!({ "ping_status": status })).await {
        tracing::debug!("Không cập nhật được trạng thái ping: {e}");
    }
}

async fn launch(st: &AppState, room: &JoinedRoom, ping: &PeerPing, mut opts: RunOpts) -> Result<Started, AppError> {
    opts.workspace_id = opts.workspace_id.filter(|w| !w.is_empty()).or_else(|| room.local_workspace_id.clone());
    let (cli, mode) = opts.check(st, "edit").await?;
    // Chỉ cần cấu hình Git hiện tại của phòng, không cần tin nào.
    let (status, body) = http::call(&url(room, &format!("messages?after_seq={}&limit=1", i64::MAX))?, &room.peer_token, None).await?;
    if status != 200 {
        return Err(http::host_error(status, &body));
    }
    let git = GitTarget::deserialize(&body["git"]).unwrap_or_default();
    let origin = local_origin(st, opts.workspace_id.as_deref()).await;
    let prompt = format!(
        "[Ping phòng {}] {} nhắn cho máy này:\n\n{}{}\n\nLàm xong thì tóm tắt ngắn.",
        ping.room_name, ping.sender_name, ping.body, directive(&git, &format!("ping-{}", ping.seq), &origin)
    );
    let title = format!("[Ping] {}", ping.body.lines().next().unwrap_or(""));
    job::start(st, Task { title, workspace_id: opts.workspace_id, cli, mode, remote: true }, prompt).await
}

/// Chạy xong thì rep vào kênh; lỗi thì để ping mở lại cho người dùng thử tiếp.
async fn settle(st: AppState, room: JoinedRoom, msg_id: String, run: Started) {
    let done = watch::drive(st.clone(), Link { base: String::new(), token: String::new(), run }).await;
    let mut body = json!({
        "channel_id": "", "body": watch::headline("Ping", &done), "branch": done.branch, "commit_sha": done.commit_sha,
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
    Input(opts): Input<RunOpts>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let id = msg_id.clone();
    let ping = st.db.run(move |c| ping_store::take(c, &id)).await?;
    let started = async {
        let room = room_of(&st, &ping.joined_room_id).await?;
        let run = launch(&st, &room, &ping, opts).await?;
        Ok::<_, AppError>((room, run))
    }
    .await;
    match started {
        Ok((room, run)) => {
            host_status(&room, &msg_id, "working").await;
            let out = json!({ "thread_id": run.thread_id, "run_id": run.run_id, "branch": run.branch });
            tokio::spawn(settle(st, room, msg_id, run));
            Ok((StatusCode::CREATED, Json(out)))
        }
        Err(e) => {
            st.db.run(move |c| ping_store::set_status(c, &msg_id, "acked")).await?;
            Err(e)
        }
    }
}
