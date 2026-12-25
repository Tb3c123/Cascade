//! Host thu hồi quyền của một thành viên.
use super::peer::Peer;
use crate::auth::unix_now;
use crate::db::rooms::members;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde_json::json;

pub async fn revoke(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((room_id, member_id)): Path<(String, String)>,
) -> Result<StatusCode, AppError> {
    me.host_only()?;
    let (room, mid) = (room_id.clone(), member_id.clone());
    if !st.db.run(move |c| members::revoke(c, &room, &mid, unix_now())).await? {
        return Err(AppError::NotFound("Không tìm thấy thành viên có thể thu hồi.".into()));
    }
    st.rooms.publish(&room_id, json!({ "type": "member_revoked", "member_id": member_id }));
    Ok(StatusCode::NO_CONTENT)
}
