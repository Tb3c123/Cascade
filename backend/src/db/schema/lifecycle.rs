//! 0.40: `threads.kind`, ghim trong DB và bảng `native_session_lifecycle`. Chỉ thêm, để lùi về 0.39 vẫn chạy.
use super::columns::ensure_column;
use crate::error::AppError;
use rusqlite::Connection;

const DDL: &str = "
CREATE TABLE IF NOT EXISTS native_session_lifecycle (
  cli TEXT NOT NULL,
  native_id TEXT NOT NULL,
  thread_id TEXT,
  kind TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT 'active',
  spawned_at INTEGER NOT NULL,
  last_used_at INTEGER NOT NULL,
  delete_after INTEGER,
  reason TEXT,
  PRIMARY KEY (cli, native_id)
);
CREATE TABLE IF NOT EXISTS app_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
";

/// Chỉ đổi thread còn `personal`; chat tiếp nối nhận loại của chat cha. Lịch `reuse` là chat của người dùng.
const BACKFILL: &str = "
UPDATE threads SET kind = 'team_ping' WHERE kind = 'personal' AND id IN
  (SELECT thread_id FROM team_local_runs WHERE run_id LIKE 'pa!_%' ESCAPE '!');
UPDATE threads SET kind = 'team_issue' WHERE kind = 'personal' AND id IN
  (SELECT thread_id FROM team_local_runs UNION SELECT thread_id FROM team_issue_runs);
UPDATE threads SET kind = 'schedule' WHERE kind = 'personal' AND id IN
  (SELECT r.thread_id FROM schedule_runs r JOIN schedules s ON s.id = r.schedule_id WHERE s.thread_mode = 'new');
WITH RECURSIVE heir(id, kind) AS (
  SELECT id, kind FROM threads WHERE kind != 'personal'
  UNION SELECT t.id, h.kind FROM threads t JOIN heir h ON t.parent_thread_id = h.id WHERE t.kind = 'personal')
UPDATE threads SET kind = (SELECT h.kind FROM heir h WHERE h.id = threads.id)
  WHERE kind = 'personal' AND id IN (SELECT id FROM heir);
INSERT INTO app_meta (key, value) VALUES ('migrated_thread_kind', '1');
";

fn err(e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("di trú vòng đời phiên: {e}"))
}

pub fn init(conn: &Connection) -> Result<(), AppError> {
    ensure_column(conn, "threads", "kanboard_task_id", "INTEGER")?;
    ensure_column(conn, "threads", "kanboard_project_id", "INTEGER")?;
    ensure_column(conn, "threads", "is_remote_run", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(conn, "threads", "kind", "TEXT NOT NULL DEFAULT 'personal'")?;
    ensure_column(conn, "threads", "archived_at", "INTEGER")?;
    ensure_column(conn, "threads", "pinned_at", "INTEGER")?;
    ensure_column(conn, "threads", "pin_changed_at", "INTEGER")?;
    conn.execute_batch(DDL).map_err(err)?;
    let done: bool = conn
        .query_row("SELECT EXISTS(SELECT 1 FROM app_meta WHERE key = 'migrated_thread_kind')", [], |r| r.get(0))
        .map_err(err)?;
    if done {
        return Ok(());
    }
    let tx = conn.unchecked_transaction().map_err(err)?;
    tx.execute_batch(BACKFILL).map_err(err)?;
    tx.commit().map_err(err)
}
