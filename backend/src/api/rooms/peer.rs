//! Tham gia bằng mã mời, xác thực Peer và ảnh chụp trạng thái phòng.
use super::input::{new_id, required, Input};
use crate::auth::middleware::AuthSession;
use crate::auth::session::{check_attempt_lock, record_failed_attempt};
use crate::auth::{random_hex, sha256_hex, unix_now};
use crate::db::rooms::{self, members, messages, tasks, Channel, Member, Message, Room, Task};
use crate::error::AppError;
use crate::state::AppState;
use axum::async_trait;
use axum::extract::{FromRequestParts, Path, State};
use axum::http::{header, request::Parts, HeaderMap};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use subtle::ConstantTimeEq;

#[derive(Serialize)]
pub struct Snapshot {
    room: Room,
    channels: Vec<Channel>,
    members: Vec<Member>,
    online_member_ids: Vec<String>,
    messages: Vec<Message>,
    tasks: Vec<Task>,
}

pub async fn load_snapshot(st: &AppState, room_id: String, is_host: bool) -> Result<Snapshot, AppError> {
    let online = st.rooms.online(&room_id);
    st.db
        .run(move |c| {
            let mut room = rooms::get_room(c, &room_id)?;
            if !is_host {
                room.invite_code = None;
            }
            Ok(Snapshot {
                room,
                channels: rooms::list_channels(c, &room_id)?,
                members: members::list_for(c, &room_id)?,
                online_member_ids: online,
                messages: messages::recent(c, &room_id)?,
                tasks: tasks::list_for(c, &room_id)?,
            })
        })
        .await
}

pub async fn by_token(st: &AppState, room_id: &str, token: &str) -> Result<Member, AppError> {
    let (room_id, hash) = (room_id.to_string(), sha256_hex(token));
    st.db
        .run(move |c| {
            let m = members::find_by_token(c, &room_id, &hash)?
                .ok_or_else(|| AppError::Unauthorized("Peer token không hợp lệ.".into()))?;
            members::touch(c, &m.id, unix_now())?;
            Ok(m)
        })
        .await
}

pub async fn host_member(st: &AppState, room_id: &str) -> Result<Member, AppError> {
    let room_id = room_id.to_string();
    st.db
        .run(move |c| members::find_host(c, &room_id)?.ok_or_else(|| AppError::NotFound("Không tìm thấy phòng.".into())))
        .await
}

/// Người gọi route Peer: Bearer của Member, nếu không có thì cookie của Host.
pub struct Peer(pub Member);

#[async_trait]
impl FromRequestParts<AppState> for Peer {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, Self::Rejection> {
        let Path(params) = Path::<HashMap<String, String>>::from_request_parts(parts, st)
            .await
            .map_err(|_| AppError::BadRequest("Đường dẫn không hợp lệ.".into()))?;
        let room_id = params.get("id").cloned().unwrap_or_default();
        let bearer = parts.headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok());
        if let Some(token) = bearer.and_then(|v| v.strip_prefix("Bearer ")) {
            return Ok(Self(by_token(st, &room_id, token.trim()).await?));
        }
        AuthSession::from_request_parts(parts, st).await?;
        Ok(Self(host_member(st, &room_id).await?))
    }
}

#[derive(Deserialize)]
pub struct JoinReq {
    invite_code: String,
    display_name: String,
    device_label: String,
}

pub async fn join(
    State(st): State<AppState>,
    Path(room_id): Path<String>,
    headers: HeaderMap,
    Input(req): Input<JoinReq>,
) -> Result<Json<Value>, AppError> {
    let now = unix_now();
    let token = random_hex::<32>()?;
    let member = Member {
        id: new_id("mb")?,
        room_id: room_id.clone(),
        display_name: required(&req.display_name, "Tên hiển thị", 60)?,
        device_label: required(&req.device_label, "Nhãn máy", 60)?,
        role: "member".into(),
        joined_at: now,
        last_seen_at: now,
    };
    let scope = format!("room_join:{room_id}:{}", crate::terminal::client_ip(&headers));
    let (hash, row, code) = (sha256_hex(&token), member.clone(), req.invite_code.trim().to_ascii_uppercase());
    st.db
        .run(move |c| {
            check_attempt_lock(c, &scope)?;
            let room = rooms::get_room(c, &row.room_id)?;
            let expected = room.invite_code.unwrap_or_default();
            if !bool::from(expected.as_bytes().ct_eq(code.as_bytes())) {
                record_failed_attempt(c, &scope)?;
                return Err(AppError::Forbidden("Mã mời không đúng.".into()));
            }
            if room.invite_expires_at <= now {
                return Err(AppError::Forbidden("Mã mời đã hết hạn, hãy xin mã mới.".into()));
            }
            members::insert(c, &row, Some(&hash))
        })
        .await?;
    let snapshot = load_snapshot(&st, room_id, false).await?;
    Ok(Json(json!({ "member_id": member.id, "peer_token": token, "snapshot": snapshot })))
}

pub async fn snapshot(
    State(st): State<AppState>,
    Peer(me): Peer,
) -> Result<Json<Snapshot>, AppError> {
    let is_host = me.role == "host";
    Ok(Json(load_snapshot(&st, me.room_id, is_host).await?))
}
