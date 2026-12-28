//! Nhiều dự án theo phòng (0.30): Project của Host, map Project → thư mục và nhãn nhóm của từng máy.
use crate::db::schema::columns::ensure_column;
use crate::error::AppError;
use rusqlite::Connection;

// `host_url` rỗng = phòng do máy này làm Host; hai bảng cục bộ không bao giờ gửi đi máy khác.
const DDL: &str = "
CREATE TABLE IF NOT EXISTS team_room_projects (
  id TEXT PRIMARY KEY,
  room_id TEXT NOT NULL REFERENCES team_rooms(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  git_repo_url TEXT NOT NULL DEFAULT '',
  git_base_branch TEXT NOT NULL DEFAULT 'main',
  git_push_mode TEXT NOT NULL DEFAULT 'branch',
  archived_at INTEGER,
  created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS team_local_projects (
  host_url TEXT NOT NULL,
  room_id TEXT NOT NULL,
  project_id TEXT NOT NULL,
  workspace_id TEXT NOT NULL,
  PRIMARY KEY (host_url, room_id, project_id)
);
CREATE TABLE IF NOT EXISTS team_local_rooms (
  host_url TEXT NOT NULL,
  room_id TEXT NOT NULL,
  group_label TEXT NOT NULL,
  PRIMARY KEY (host_url, room_id)
);
";

pub fn init(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(DDL).map_err(|e| AppError::Internal(format!("init dự án phòng nhóm: {e}")))?;
    // Không dùng khóa ngoại: SQLite không thêm được FK an toàn cho bảng cũ, mã tự kiểm.
    ensure_column(conn, "team_issues", "project_id", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column(conn, "team_issue_runs", "target_json", "TEXT NOT NULL DEFAULT ''")
}
