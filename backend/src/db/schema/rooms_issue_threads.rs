//! Gom "1 Issue = 1 chat" (0.41): mapping Issue → thread và mốc `done_at` để tính hạn dọn.
use crate::db::schema::columns::ensure_column;
use crate::error::AppError;
use rusqlite::Connection;

// `host_url` rỗng = phòng do máy này làm Host. Bảng cục bộ, không gửi đi máy khác.
const DDL: &str = "
CREATE TABLE IF NOT EXISTS team_issue_threads (
  thread_id TEXT PRIMARY KEY REFERENCES threads(id) ON DELETE CASCADE,
  host_url TEXT NOT NULL,
  room_id TEXT NOT NULL,
  issue_id TEXT NOT NULL,
  workspace_id TEXT NOT NULL,
  agent_id TEXT NOT NULL,
  is_remote_run INTEGER NOT NULL,
  is_current INTEGER NOT NULL DEFAULT 1,
  done_at INTEGER,
  created_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_team_issue_threads_current ON team_issue_threads
  (host_url, room_id, issue_id, workspace_id, agent_id, is_remote_run) WHERE is_current = 1;
";

pub fn init(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(DDL).map_err(|e| AppError::Internal(format!("init chat theo Issue: {e}")))?;
    ensure_column(conn, "team_issues", "done_at", "INTEGER")
}
