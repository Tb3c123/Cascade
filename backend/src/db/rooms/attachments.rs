//! Kho ảnh đính kèm: ghi tạm, gắn vào tin, đọc theo tin, hạn mức phòng và dọn mồ côi.
use super::{err, list, AttachmentMeta, Message};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};

pub struct Attachment {
    pub id: String,
    pub room_id: String,
    pub member_id: String,
    pub media_type: String,
    pub size_bytes: i64,
    pub file_key: String,
    pub created_at: i64,
}

/// Ảnh tạm, chưa gắn tin nào.
pub fn insert(conn: &Connection, a: &Attachment) -> Result<(), AppError> {
    let sql = "INSERT INTO team_attachments (id, room_id, member_id, media_type, size_bytes, file_key, created_at)
               VALUES (?1,?2,?3,?4,?5,?6,?7)";
    let args = params![a.id, a.room_id, a.member_id, a.media_type, a.size_bytes, a.file_key, a.created_at];
    conn.execute(sql, args).map_err(err)?;
    Ok(())
}

pub fn delete(conn: &Connection, room_id: &str, id: &str) -> Result<(), AppError> {
    conn.execute("DELETE FROM team_attachments WHERE room_id = ?1 AND id = ?2", [room_id, id]).map_err(err)?;
    Ok(())
}

/// Gắn ảnh vào tin; ảnh phải cùng phòng, cùng người gửi và chưa gắn. Người gọi bọc transaction.
pub fn bind(conn: &Connection, room_id: &str, member_id: &str, message_id: &str, ids: &[String]) -> Result<(), AppError> {
    let sql = "UPDATE team_attachments SET message_id = ?4
               WHERE id = ?1 AND room_id = ?2 AND member_id = ?3 AND message_id = ''";
    for id in ids {
        if conn.execute(sql, [id.as_str(), room_id, member_id, message_id]).map_err(err)? == 0 {
            return Err(AppError::BadRequest("Ảnh đính kèm không hợp lệ hoặc đã gửi, hãy tải lại ảnh.".into()));
        }
    }
    Ok(())
}

/// Điền `attachments` cho cả loạt tin bằng một truy vấn.
pub fn fill(conn: &Connection, room_id: &str, messages: &mut [Message]) -> Result<(), AppError> {
    let ids: Vec<&str> = messages.iter().map(|m| m.id.as_str()).collect();
    let ids = serde_json::to_string(&ids).map_err(|e| AppError::Internal(format!("kho ảnh: {e}")))?;
    let sql = "SELECT message_id, id, media_type, size_bytes FROM team_attachments
               WHERE room_id = ?1 AND message_id IN (SELECT value FROM json_each(?2)) ORDER BY created_at, rowid";
    let found: Vec<(String, AttachmentMeta)> = list(conn, sql, [room_id, ids.as_str()], |r| {
        Ok((r.get(0)?, AttachmentMeta { id: r.get(1)?, media_type: r.get(2)?, size_bytes: r.get(3)? }))
    })?;
    for (message_id, meta) in found {
        if let Some(m) = messages.iter_mut().find(|m| m.id == message_id) {
            m.attachments.push(meta);
        }
    }
    Ok(())
}

/// `(file_key, media_type)` của ảnh thuộc đúng phòng.
pub fn find(conn: &Connection, room_id: &str, id: &str) -> Result<Option<(String, String)>, AppError> {
    let sql = "SELECT file_key, media_type FROM team_attachments WHERE room_id = ?1 AND id = ?2";
    conn.query_row(sql, [room_id, id], |r| Ok((r.get(0)?, r.get(1)?))).optional().map_err(err)
}

pub fn room_bytes(conn: &Connection, room_id: &str) -> Result<i64, AppError> {
    let sql = "SELECT COALESCE(SUM(size_bytes), 0) FROM team_attachments WHERE room_id = ?1";
    conn.query_row(sql, [room_id], |r| r.get(0)).map_err(err)
}

/// Xóa dòng chưa gắn tin tạo trước `before`; trả `(room_id, file_key)` để dọn tệp.
pub fn purge_orphans(conn: &Connection, before: i64) -> Result<Vec<(String, String)>, AppError> {
    let sql = "DELETE FROM team_attachments WHERE message_id = '' AND created_at < ?1 RETURNING room_id, file_key";
    list(conn, sql, [before], |r| Ok((r.get(0)?, r.get(1)?)))
}
