//! Bảng `schedules` (lịch chạy của cả 3 CLI) và `schedule_runs` (lịch sử các lần chạy).
use super::columns::ensure_column;
use crate::error::AppError;
use rusqlite::Connection;

pub fn init(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schedules (
          id TEXT PRIMARY KEY,
          title TEXT NOT NULL,
          workspace_id TEXT,
          thread_id TEXT,
          thread_mode TEXT NOT NULL DEFAULT 'new' CHECK (thread_mode IN ('new','reuse')),
          cli TEXT NOT NULL DEFAULT 'auto',
          tier TEXT NOT NULL DEFAULT 'balanced',
          execution_mode TEXT NOT NULL DEFAULT 'auto',
          prompt TEXT NOT NULL,
          cron_expr TEXT,
          run_once_at INTEGER,
          enabled INTEGER NOT NULL DEFAULT 1,
          next_run_at INTEGER,
          last_run_at INTEGER,
          last_status TEXT,
          last_thread_id TEXT,
          last_error TEXT,
          fail_streak INTEGER NOT NULL DEFAULT 0,
          max_runs INTEGER,
          run_count INTEGER NOT NULL DEFAULT 0,
          created_at INTEGER NOT NULL,
          updated_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS schedules_due ON schedules(enabled, next_run_at);
        CREATE TABLE IF NOT EXISTS schedule_runs (
          id TEXT PRIMARY KEY,
          schedule_id TEXT NOT NULL REFERENCES schedules(id) ON DELETE CASCADE,
          thread_id TEXT,
          status TEXT NOT NULL,
          error TEXT,
          started_at INTEGER NOT NULL,
          finished_at INTEGER
        );
        CREATE INDEX IF NOT EXISTS schedule_runs_recent ON schedule_runs(schedule_id, started_at DESC);",
    )
    .map_err(|e| AppError::Internal(format!("init schedules: {e}")))?;
    ensure_column(conn, "schedules", "room_id", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column(conn, "schedules", "agent_id", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column(conn, "schedule_runs", "summary", "TEXT NOT NULL DEFAULT ''")
}
