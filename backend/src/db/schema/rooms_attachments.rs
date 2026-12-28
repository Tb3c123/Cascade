//! Ảnh đính kèm của Teams Chat (0.33): siêu dữ liệu; byte ảnh nằm trong `data_dir/room_attachments`.
use crate::error::AppError;
use rusqlite::Connection;

// `message_id` rỗng = đã tải lên nhưng chưa gắn vào tin nào.
const DDL: &str = "
CREATE TABLE IF NOT EXISTS team_attachments (
  id TEXT PRIMARY KEY,
  room_id TEXT NOT NULL REFERENCES team_rooms(id) ON DELETE CASCADE,
  message_id TEXT NOT NULL DEFAULT '',
  member_id TEXT NOT NULL,
  media_type TEXT NOT NULL,
  size_bytes INTEGER NOT NULL,
  file_key TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS team_attachments_message ON team_attachments(room_id, message_id);
";

pub fn init(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(DDL).map_err(|e| AppError::Internal(format!("init ảnh phòng nhóm: {e}")))
}
