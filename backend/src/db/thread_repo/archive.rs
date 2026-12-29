//! Cất kho hội thoại. Không đụng `updated_at`, `pinned_at` hay phiên CLI.
use super::map_err;
use crate::error::AppError;
use rusqlite::{params, Connection};

pub fn set_archived(conn: &Connection, id: &str, archived_at: Option<i64>) -> Result<(), AppError> {
    conn.execute("UPDATE threads SET archived_at = ?2 WHERE id = ?1", params![id, archived_at])
        .map(|_| ())
        .map_err(|e| map_err("set_archived", e))
}
