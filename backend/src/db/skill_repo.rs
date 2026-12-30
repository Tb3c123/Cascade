//! Bảng `message_skills`: skill được giao và skill thật sự đã đọc của từng tin trả lời.
use crate::error::AppError;
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize)]
pub struct MessageSkill {
    pub message_id: String,
    /// `None`: chính Lead dùng.
    pub worker_id: Option<String>,
    pub slug: String,
    pub source: String,
    pub plugin_id: Option<String>,
    /// `read` | `assigned`.
    pub kind: String,
    pub at: i64,
}

fn err(e: rusqlite::Error) -> AppError { AppError::Internal(format!("message_skills: {e}")) }

/// `false` nếu đã có hoặc tin không tồn tại. SQLite coi mọi `NULL` là khác nhau trong `UNIQUE`,
/// nên dòng của Lead (`worker_id` rỗng) phải tự kiểm trùng bằng `IS`.
pub fn insert(conn: &Connection, s: &MessageSkill) -> Result<bool, AppError> {
    conn.execute(
        "INSERT OR IGNORE INTO message_skills (message_id, worker_id, slug, source, plugin_id, kind, at)
         SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7 WHERE EXISTS (SELECT 1 FROM messages WHERE id = ?1)
           AND NOT EXISTS (SELECT 1 FROM message_skills WHERE message_id = ?1 AND worker_id IS ?2 AND slug = ?3 AND kind = ?6)",
        params![s.message_id, s.worker_id, s.slug, s.source, s.plugin_id, s.kind, s.at],
    ).map(|n| n > 0).map_err(err)
}

/// Skill của các tin có `seq` trong `[from, to]`, gom theo `message_id`.
pub fn by_message_between(conn: &Connection, thread_id: &str, from: i64, to: i64) -> Result<HashMap<String, Vec<MessageSkill>>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT s.message_id, s.worker_id, s.slug, s.source, s.plugin_id, s.kind, s.at
         FROM messages m JOIN message_skills s ON s.message_id = m.id
         WHERE m.thread_id = ?1 AND m.seq BETWEEN ?2 AND ?3 ORDER BY s.id",
    ).map_err(err)?;
    let rows = stmt.query_map(params![thread_id, from, to], |r| Ok(MessageSkill {
        message_id: r.get(0)?, worker_id: r.get(1)?, slug: r.get(2)?, source: r.get(3)?,
        plugin_id: r.get(4)?, kind: r.get(5)?, at: r.get(6)?,
    })).map_err(err)?;
    let mut out: HashMap<String, Vec<MessageSkill>> = HashMap::new();
    for row in rows {
        let row = row.map_err(err)?;
        out.entry(row.message_id.clone()).or_default().push(row);
    }
    Ok(out)
}
