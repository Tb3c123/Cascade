//! Kéo bù tin theo `after_seq` và cập nhật trạng thái `@ping`.
use super::input::Input;
use super::peer::Peer;
use crate::db::rooms::{self, channels, messages, Message};
use crate::error::AppError;
use crate::rooms::git_target::GitTarget;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct ListQuery {
    after_seq: Option<i64>,
    limit: Option<i64>,
}

#[derive(Deserialize)]
pub struct StatusReq {
    ping_status: String,
}

pub async fn list(State(st): State<AppState>, Peer(me): Peer, Query(q): Query<ListQuery>) -> Result<Json<Value>, AppError> {
    let (after, limit) = (q.after_seq.unwrap_or(0).max(0), q.limit.unwrap_or(100).clamp(1, 500));
    let out = st
        .db
        .run(move |c| {
            let room = rooms::get_room(c, &me.room_id)?;
            let git = GitTarget::of(&room);
            Ok(json!({
                "messages": messages::after(c, &me.room_id, after, limit)?,
                "latest_seq": messages::latest_seq(c, &me.room_id)?,
                "git": git,
                // Máy Member cần tên kênh để đặt tiêu đề chuông.
                "channels": channels::list_for(c, &me.room_id)?,
            }))
        })
        .await?;
    Ok(Json(out))
}

/// Đổi trạng thái rồi phát cho mọi máy; tin đã `replied` thì giữ nguyên.
pub(super) async fn set_status(st: &AppState, room_id: &str, id: &str, status: &str) -> Result<Message, AppError> {
    let (room, id, status) = (room_id.to_string(), id.to_string(), status.to_string());
    let message = st
        .db
        .run(move |c| {
            if messages::get(c, &room, &id)?.ping_status != "replied" {
                messages::set_ping_status(c, &room, &id, &status)?;
            }
            messages::get(c, &room, &id)
        })
        .await?;
    st.rooms.publish(room_id, json!({ "type": "message_updated", "message": message }));
    Ok(message)
}

pub async fn status(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((_, id)): Path<(String, String)>,
    Input(req): Input<StatusReq>,
) -> Result<Json<Message>, AppError> {
    if !["acked", "working", "replied"].contains(&req.ping_status.as_str()) {
        return Err(AppError::BadRequest("Trạng thái ping phải là acked, working hoặc replied.".into()));
    }
    let (room, mid) = (me.room_id.clone(), id.clone());
    let message = st.db.run(move |c| messages::get(c, &room, &mid)).await?;
    if message.target_member_id.is_empty() {
        return Err(AppError::BadRequest("Tin này không ping máy nào.".into()));
    }
    if message.target_member_id != me.id {
        me.host_only()?;
    }
    Ok(Json(set_status(&st, &me.room_id, &id, &req.ping_status).await?))
}
