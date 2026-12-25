//! Member: nhớ hoặc bỏ phòng đã tham gia trên Cascade của mình.
use super::input::{new_id, required, Input};
use crate::auth::middleware::AuthSession;
use crate::auth::unix_now;
use crate::db::rooms::{joined, JoinedRoom};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;

pub async fn save(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Input(mut req): Input<JoinedRoom>,
) -> Result<(StatusCode, Json<JoinedRoom>), AppError> {
    req.host_url = required(&req.host_url, "Địa chỉ phòng", 500)?.trim_end_matches('/').to_string();
    if !req.host_url.starts_with("https://") && !req.host_url.starts_with("http://") {
        return Err(AppError::BadRequest("Địa chỉ phòng phải bắt đầu bằng http:// hoặc https://.".into()));
    }
    req.room_id = required(&req.room_id, "Mã phòng", 64)?;
    req.room_name = required(&req.room_name, "Tên phòng", 80)?;
    req.member_id = required(&req.member_id, "Mã thành viên", 64)?;
    req.peer_token = required(&req.peer_token, "Peer token", 200)?;
    req.display_name = required(&req.display_name, "Tên hiển thị", 60)?;
    req.device_label = required(&req.device_label, "Nhãn máy", 60)?;
    req.id = new_id("jr")?;
    req.joined_at = unix_now();
    let row = req.clone();
    st.db.run(move |c| joined::save(c, &row)).await?;
    Ok((StatusCode::CREATED, Json(req)))
}

pub async fn remove(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    if !st.db.run(move |c| joined::delete(c, &id)).await? {
        return Err(AppError::NotFound("Không tìm thấy phòng đã tham gia.".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}
