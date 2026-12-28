//! Chuông thông báo của máy này: chỉ phiên đăng nhập, không mở CORS.
use super::input::Input;
use crate::auth::middleware::AuthSession;
use crate::db::rooms::notifications::{self, Mark};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct ListQuery {
    after_id: Option<i64>,
    limit: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ReadReq {
    ids: Option<Vec<i64>>,
    up_to_id: Option<i64>,
    thread_id: Option<String>,
    host_url: Option<String>,
    room_id: Option<String>,
    channel_id: Option<String>,
}

/// Đúng một trong bốn dạng; gửi thiếu hoặc lẫn thì từ chối để không đánh dấu nhầm.
fn mark(r: ReadReq) -> Result<Mark, AppError> {
    let room = r.host_url.is_some() || r.room_id.is_some() || r.channel_id.is_some();
    let forms = [r.ids.is_some(), r.up_to_id.is_some(), r.thread_id.is_some(), room];
    let found = if forms.iter().filter(|f| **f).count() != 1 {
        None
    } else if let Some(ids) = r.ids {
        Some(Mark::Ids(ids))
    } else if let Some(id) = r.up_to_id {
        Some(Mark::UpTo(id))
    } else if let Some(id) = r.thread_id {
        (!id.is_empty()).then_some(Mark::Thread(id))
    } else {
        let host_url = r.host_url.unwrap_or_default();
        r.room_id.zip(r.channel_id).map(|(room_id, channel_id)| Mark::Channel { host_url, room_id, channel_id })
    };
    found.ok_or_else(|| AppError::BadRequest("Cần đúng một trong: ids, up_to_id, thread_id hoặc phòng và kênh.".into()))
}

pub async fn list(State(st): State<AppState>, AuthSession(_): AuthSession, Query(q): Query<ListQuery>) -> Result<Json<Value>, AppError> {
    let (after, limit) = (q.after_id.unwrap_or(0).max(0), q.limit.unwrap_or(50).clamp(1, 500));
    let (items, unread, latest_id) = st.db.run(move |c| notifications::list(c, after, limit)).await?;
    Ok(Json(json!({ "items": items, "unread": unread, "latest_id": latest_id })))
}

pub async fn read(State(st): State<AppState>, AuthSession(_): AuthSession, Input(req): Input<ReadReq>) -> Result<Json<Value>, AppError> {
    let mark = mark(req)?;
    let (_, unread, _) = st.db.run(move |c| {
        notifications::mark_read(c, &mark)?;
        notifications::list(c, 0, 0)
    }).await?;
    Ok(Json(json!({ "unread": unread })))
}
