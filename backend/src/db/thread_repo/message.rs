//! Một dòng tin nhắn của thread và truy vấn phân trang lùi.
use super::map_err;
use crate::error::AppError;
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct MessageRow {
    pub id: String,
    pub thread_id: String,
    pub seq: i64,
    pub run_id: String,
    pub role: String,
    pub cli: Option<String>,
    pub content: String,
    pub status: String,
    pub created_at: i64,
}

/// Tối đa `limit` tin ngay trước `before_seq`, trả theo `seq` tăng dần.
pub fn list_messages_before(conn: &Connection, thread_id: &str, before_seq: i64, limit: usize) -> Result<Vec<MessageRow>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, thread_id, seq, run_id, role, cli, content, status, created_at
         FROM messages WHERE thread_id = ?1 AND seq < ?2 ORDER BY seq DESC LIMIT ?3",
    ).map_err(|e| map_err("prepare list_messages_before", e))?;
    let mut rows = stmt.query_map(params![thread_id, before_seq, limit as i64], |r| {
        Ok(MessageRow {
            id: r.get(0)?, thread_id: r.get(1)?, seq: r.get(2)?, run_id: r.get(3)?, role: r.get(4)?,
            cli: r.get(5)?, content: r.get(6)?, status: r.get(7)?, created_at: r.get(8)?,
        })
    }).map_err(|e| map_err("query list_messages_before", e))?
        .collect::<Result<Vec<_>, _>>().map_err(|e| map_err("collect list_messages_before", e))?;
    rows.reverse();
    Ok(rows)
}

/// `(còn tin cũ hơn min_seq, tổng số tin)`; trang rỗng (`None`) thì không còn gì cũ hơn.
pub fn page_meta(conn: &Connection, thread_id: &str, min_seq: Option<i64>) -> Result<(bool, i64), AppError> {
    conn.query_row(
        "SELECT COALESCE(SUM(seq < ?2), 0) > 0, COUNT(*) FROM messages WHERE thread_id = ?1",
        params![thread_id, min_seq],
        |r| Ok((r.get(0)?, r.get(1)?)),
    ).map_err(|e| map_err("page_meta", e))
}
