//! Lịch sử tin nhắn: trang mới nhất, đi tới theo `cursor`, hoặc lùi theo `before_seq`.
use crate::api::attachment_routes::by_message_between;
use crate::auth::middleware::AuthSession;
use crate::db::{settings_repo, skill_repo, thread_repo};
use crate::error::AppError;
use crate::history::segments;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

/// Số chặng gần nhất gửi kèm để vẽ dải mốc.
const MAX_SEGMENTS: usize = 50;

#[derive(Deserialize)]
pub struct MessagesQuery {
    pub cursor: Option<i64>,
    pub limit: Option<i64>,
    /// Có giá trị thì được ưu tiên hơn `cursor`.
    pub before_seq: Option<i64>,
}

pub async fn list_messages(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
    Query(q): Query<MessagesQuery>,
) -> Result<Json<Value>, AppError> {
    let body = st.db.run(move |conn| {
        let _ = thread_repo::get_thread(conn, &id)?
            .ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
        let (items, next_cursor) = if let Some(before) = q.before_seq {
            let limit = q.limit.unwrap_or(40).clamp(1, 200) as usize;
            (thread_repo::list_messages_before(conn, &id, before, limit)?, None)
        } else {
            let limit = q.limit.unwrap_or(50).clamp(1, 100) as usize;
            let mut items = settings_repo::list_messages(conn, &id, q.cursor, limit)?;
            let next = if items.len() <= limit {
                None
            } else if q.cursor.is_none() {
                items.remove(0);
                None
            } else {
                items.truncate(limit);
                items.last().map(|m| m.seq)
            };
            (items, next)
        };
        let range = items.first().zip(items.last()).map(|(a, b)| (a.seq, b.seq));
        let (has_older, total_count) = thread_repo::page_meta(conn, &id, range.map(|r| r.0))?;
        let (attachments, skills) = match range {
            Some((from, to)) => (by_message_between(conn, &id, from, to)?, skill_repo::by_message_between(conn, &id, from, to)?),
            None => Default::default(),
        };
        let segments = segments::list_recent(conn, &id, MAX_SEGMENTS)?;
        let mut items = items;
        items.iter_mut().filter(|m| m.role == "assistant")
            .for_each(|m| m.content = crate::runner::question::normalize_content(&m.content));
        Ok(json!({ "items": items, "next_cursor": next_cursor, "attachments": attachments, "skills": skills,
            "has_older": has_older, "total_count": total_count, "segments": segments }))
    }).await?;
    Ok(Json(body))
}
