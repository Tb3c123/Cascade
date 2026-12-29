//! Lịch sử tệp đính kèm và làm sạch tên tệp.
use crate::error::AppError;

/// Tệp đã gắn vào tin nhắn của thread, theo số thứ tự tin: để lịch sử chat hiện lại ảnh.
pub fn by_message(conn: &rusqlite::Connection, thread_id: &str) -> Result<serde_json::Map<String, serde_json::Value>, AppError> {
    by_message_between(conn, thread_id, i64::MIN, i64::MAX)
}

/// Chỉ tệp của các tin có `seq` trong `[from, to]` (một trang lịch sử).
pub fn by_message_between(conn: &rusqlite::Connection, thread_id: &str, from: i64, to: i64) -> Result<serde_json::Map<String, serde_json::Value>, AppError> {
    let err = |e: rusqlite::Error| AppError::Internal(format!("attachments by message: {e}"));
    let mut stmt = conn.prepare("SELECT message_seq, id, filename, media_type FROM attachments
        WHERE thread_id = ?1 AND message_seq BETWEEN ?2 AND ?3 ORDER BY created_at").map_err(err)?;
    let mut out = serde_json::Map::new();
    let rows = stmt.query_map(rusqlite::params![thread_id, from, to], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?))).map_err(err)?;
    for row in rows {
        let (seq, id, filename, media_type) = row.map_err(err)?;
        let list = out.entry(seq.to_string()).or_insert_with(|| serde_json::json!([]));
        if let Some(a) = list.as_array_mut() { a.push(serde_json::json!({ "id": id, "filename": filename, "media_type": media_type })); }
    }
    Ok(out)
}

pub(super) fn sanitize_filename(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if clean.is_empty() {
        "upload.bin".to_string()
    } else {
        clean.chars().take(80).collect()
    }
}
