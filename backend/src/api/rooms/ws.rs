//! WebSocket phòng: đẩy sự kiện, giữ presence, ping để phát hiện máy đã mất kết nối.
use super::peer::{by_token, host_member};
use crate::auth::middleware::AuthSession;
use crate::auth::session::check_origin;
use crate::error::AppError;
use crate::rooms::hub::Presence;
use crate::state::AppState;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{FromRequestParts, Path, Query, State};
use axum::http::request::Parts;
use axum::response::Response;
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;
use tokio::sync::broadcast::Receiver;
use tokio::time::{interval, timeout, Instant};

const PING_EVERY: Duration = Duration::from_secs(30);
const IDLE_LIMIT: Duration = Duration::from_secs(75);

#[derive(Deserialize)]
pub struct WsQuery {
    token: Option<String>,
}

pub async fn upgrade(
    State(st): State<AppState>,
    Path(room_id): Path<String>,
    Query(q): Query<WsQuery>,
    mut parts: Parts,
    upgrade: WebSocketUpgrade,
) -> Result<Response, AppError> {
    let me = match q.token {
        Some(token) => by_token(&st, &room_id, &token).await?,
        None => {
            // Cookie được trình duyệt tự gửi: phải cùng Origin để trang khác không nghe lén.
            check_origin(&parts.headers)?;
            AuthSession::from_request_parts(&mut parts, &st).await?;
            host_member(&st, &room_id).await?
        }
    };
    Ok(upgrade.max_message_size(4096).on_upgrade(move |socket| async move {
        let (rx, presence) = st.rooms.join(&me.room_id, &me.id);
        relay(socket, rx, presence, me.id).await;
    }))
}

async fn push(socket: &mut WebSocket, msg: Message) -> bool {
    matches!(timeout(Duration::from_secs(10), socket.send(msg)).await, Ok(Ok(())))
}

async fn relay(mut socket: WebSocket, mut rx: Receiver<Value>, _presence: Presence, me: String) {
    let mut ping = interval(PING_EVERY);
    let mut last_seen = Instant::now();
    loop {
        let alive = tokio::select! {
            // Lỗi nhận (phòng bị xóa hoặc tụt quá xa) thì đóng để client nối lại và tải snapshot.
            event = rx.recv() => match event {
                // Người bị thu hồi nhận đúng sự kiện đó rồi bị ngắt, không nghe tiếp phòng.
                Ok(v) => push(&mut socket, Message::Text(v.to_string())).await
                    && !(v["type"] == "member_revoked" && v["member_id"] == me.as_str()),
                Err(_) => false,
            },
            incoming = socket.recv() => {
                last_seen = Instant::now();
                !matches!(incoming, None | Some(Err(_)) | Some(Ok(Message::Close(_))))
            }
            _ = ping.tick() => last_seen.elapsed() < IDLE_LIMIT && push(&mut socket, Message::Ping(Vec::new())).await,
        };
        if !alive {
            break;
        }
    }
    let _ = push(&mut socket, Message::Close(None)).await;
}
