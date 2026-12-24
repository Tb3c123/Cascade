//! Bảng `shared_reports`: lưu link chia sẻ báo cáo HTML tự hủy sau 48h.
use crate::error::AppError;
use rusqlite::Connection;

pub fn init(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS shared_reports (
          id TEXT PRIMARY KEY,
          token_hash TEXT NOT NULL UNIQUE,
          title TEXT NOT NULL,
          source_path TEXT NOT NULL,
          expires_at INTEGER NOT NULL,
          revoked INTEGER NOT NULL DEFAULT 0 CHECK (revoked IN (0,1)),
          created_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS shared_reports_expires ON shared_reports(expires_at);",
    )
    .map_err(|e| AppError::Internal(format!("init shared_reports: {e}")))
}
