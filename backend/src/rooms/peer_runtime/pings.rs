//! API cục bộ cho `@ping` nhắm máy này: xem hộp và "Để máy này tự làm".
use super::job::Started;
use super::ping_launch::{launch, PingReq};
use super::ping_store;
use super::poller::url;
use super::watch::{self, Link};
use super::{http, room_of};
use crate::api::rooms::input::Input;
use crate::auth::middleware::AuthSession;
use crate::db::rooms::JoinedRoom;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};

pub async fn list(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    let items = st.db.run(ping_store::open).await?;
    Ok(Json(json!({ "items": items })))
}

/// Trả `false` khi Host chưa trả lời được (mất mạng, lỗi 5xx) nên còn đáng thử lại.
pub(crate) async fn host_status(room: &JoinedRoom, msg_id: &str, status: &str) -> bool {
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

/// Chạy xong thì rep vào kênh; lỗi thì để ping mở lại cho người dùng thử tiếp.
pub(crate) async fn settle(st: AppState, room: JoinedRoom, msg_id: String, channel: String, run: Started) {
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
