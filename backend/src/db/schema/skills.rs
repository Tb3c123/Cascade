//! 0.46: skill được giao và đã đọc theo tin trả lời. Chỉ thêm bảng, để lùi về 0.45 vẫn chạy.
use crate::error::AppError;
use rusqlite::Connection;

const DDL: &str = "
CREATE TABLE IF NOT EXISTS message_skills (
  id INTEGER PRIMARY KEY,
  message_id TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
  worker_id TEXT,
  slug TEXT NOT NULL,
  source TEXT NOT NULL,
  plugin_id TEXT,
  kind TEXT NOT NULL DEFAULT 'read',
  at INTEGER NOT NULL,
  UNIQUE (message_id, worker_id, slug, kind)
);
";

pub fn init(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(DDL).map_err(|e| AppError::Internal(format!("init message_skills ddl: {e}")))
}
