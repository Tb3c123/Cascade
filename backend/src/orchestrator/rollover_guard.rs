//! Một thread chỉ được tạo một chat tiếp nối, dù bấm dồn hay bấm từ nhiều tab.
use crate::db::thread_repo::{self, ThreadRow};
use crate::error::AppError;
use crate::orchestrator::rollover::execute_rollover;
use crate::state::AppState;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct RolloverLocks(Arc<Mutex<HashSet<String>>>);

pub struct RolloverTicket {
    locks: RolloverLocks,
    thread_id: String,
}

impl RolloverLocks {
    pub fn acquire(&self, thread_id: &str) -> Result<RolloverTicket, AppError> {
        let mut busy = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if !busy.insert(thread_id.to_string()) {
            return Err(AppError::Conflict("Đang tạo chat mới cho hội thoại này, đợi một chút.".into()));
        }
        Ok(RolloverTicket { locks: self.clone(), thread_id: thread_id.to_string() })
    }
}

impl Drop for RolloverTicket {
    fn drop(&mut self) {
        self.locks.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.thread_id);
    }
}

/// Tạo chat tiếp nối đúng một lần: khóa khi đang chạy, dùng lại chat đã tạo.
pub async fn rollover_once(st: &AppState, id: String, cli: Option<&str>, create: bool) -> Result<Value, AppError> {
    let _ticket = st.rollovers.acquire(&id)?;
    let (thread, child) = st.db.run(move |conn| {
        let thread = thread_repo::get_thread(conn, &id)?.ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
        let child = if create { existing_child(conn, &id)? } else { None };
        Ok((thread, child))
    }).await?;
    if let Some(new_thread) = child {
        return Ok(json!({ "new_thread": new_thread, "summary_lines": [], "reset_clis": [], "reused": true }));
    }
    Ok(json!(execute_rollover(st, &thread, cli, create).await?))
}

/// Chat tiếp nối đã có, khi hội thoại gốc chưa có tin nhắn nào mới hơn nó.
pub fn existing_child(conn: &rusqlite::Connection, parent: &str) -> Result<Option<ThreadRow>, AppError> {
    let found: Result<String, _> = conn.query_row(
        "SELECT t.id FROM threads t WHERE t.parent_thread_id = ?1 AND NOT EXISTS
           (SELECT 1 FROM messages m WHERE m.thread_id = ?1 AND m.created_at > t.created_at)
         ORDER BY t.created_at DESC LIMIT 1",
        [parent],
        |r| r.get(0),
    );
    match found {
        Ok(id) => thread_repo::get_thread(conn, &id),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(AppError::Internal(format!("tìm chat tiếp nối: {e}"))),
    }
}
