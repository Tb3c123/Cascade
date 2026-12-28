//! Chuông thông báo của riêng máy này: bảng `notifications`, không gửi đi máy khác.
use crate::error::AppError;
use rusqlite::Connection;

const DDL: &str = "
CREATE TABLE IF NOT EXISTS notifications (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  dedupe_key TEXT NOT NULL UNIQUE,
  kind TEXT NOT NULL,
  title TEXT NOT NULL,
  body TEXT NOT NULL,
  thread_id TEXT NOT NULL DEFAULT '',
  host_url TEXT NOT NULL DEFAULT '',
  room_id TEXT NOT NULL DEFAULT '',
  channel_id TEXT NOT NULL DEFAULT '',
  issue_id TEXT NOT NULL DEFAULT '',
  message_id TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  read_at INTEGER
);
CREATE INDEX IF NOT EXISTS notifications_unread ON notifications(id) WHERE read_at IS NULL;
";

pub fn init(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(DDL).map_err(|e| AppError::Internal(format!("init thông báo: {e}")))
}
