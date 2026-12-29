//! Ghi chỉ mục cho một tin đã chốt nội dung.
use super::{atomic, db_err, normalize};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};

/// Lập hoặc lập lại chỉ mục; trả số byte nội dung đã đọc. Tin đang chạy thì bỏ qua.
/// Tin không còn chữ nào vẫn có dòng `message_docs` để backfill không xét lại.
pub fn index_message(conn: &Connection, message_id: &str) -> Result<usize, AppError> {
    let row: Option<(String, i64, String)> = conn.query_row(
        "SELECT thread_id, seq, content FROM messages WHERE id = ?1 AND status NOT IN ('pending','streaming')",
        [message_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    ).optional().map_err(db_err)?;
    let Some((thread_id, seq, content)) = row else { return Ok(0) };
    let body = normalize::clean(&content);
    atomic(conn, || {
        conn.execute("DELETE FROM message_docs WHERE message_id = ?1", [message_id]).map_err(db_err)?;
        conn.execute("INSERT INTO message_docs (message_id, thread_id, seq) VALUES (?1, ?2, ?3)", params![message_id, thread_id, seq])
            .map_err(db_err)?;
        conn.execute("INSERT INTO message_fts (rowid, body, refs) VALUES (?1, ?2, ?3)",
            params![conn.last_insert_rowid(), normalize::fold(&body), normalize::refs(&body)]).map_err(db_err)?;
        Ok(content.len())
    })
}

/// Gỡ chỉ mục của các tin từ `seq` trở đi; trigger dọn dòng FTS5.
pub fn remove_from_seq(conn: &Connection, thread_id: &str, seq: i64) -> Result<(), AppError> {
    conn.execute("DELETE FROM message_docs WHERE thread_id = ?1 AND seq >= ?2", params![thread_id, seq]).map_err(db_err)?;
    Ok(())
}
