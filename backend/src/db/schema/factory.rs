//! DDL cho Software Factory: bảng `crew_steps` và cột mở rộng của `crew_sessions`.
//! Giá trị `stage`/`status` kiểm bằng Rust, không dùng `CHECK`, để dễ nâng cấp.
use super::columns::ensure_column;
use crate::error::AppError;
use rusqlite::Connection;

const FACTORY_DDL: &str = "
CREATE TABLE IF NOT EXISTS crew_steps (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES crew_sessions(id) ON DELETE CASCADE,
  seq INTEGER NOT NULL,
  round_no INTEGER NOT NULL DEFAULT 1,
  stage TEXT NOT NULL,
  role TEXT NOT NULL,
  cli TEXT NOT NULL DEFAULT '',
  permission TEXT NOT NULL DEFAULT 'write',
  worker_id TEXT,
  message_id TEXT,
  status TEXT NOT NULL DEFAULT 'pending',
  defects INTEGER NOT NULL DEFAULT 0,
  summary TEXT NOT NULL DEFAULT '',
  evidence_json TEXT,
  started_at INTEGER NOT NULL,
  ended_at INTEGER,
  UNIQUE(session_id, seq)
);
CREATE INDEX IF NOT EXISTS crew_steps_by_session ON crew_steps(session_id, seq);
";

/// 0.47.2: Thread cũ đã chạy dây chuyền thuộc phòng Factory. Đề xuất chưa chạy phải ở lại
/// phòng Trao đổi, vì chỉ từ đó mới điều lệnh được.
const ADOPT_FACTORY_THREADS: &str = "
UPDATE threads SET workflow = 'factory'
WHERE workflow = 'chat' AND EXISTS (
  SELECT 1 FROM crew_sessions s WHERE s.thread_id = threads.id AND s.mode = 'factory'
    AND (s.status IN ('active','done') OR s.plan_locked_at IS NOT NULL
      OR EXISTS (SELECT 1 FROM crew_steps p WHERE p.session_id = s.id)));
";

pub fn init(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(FACTORY_DDL)
        .map_err(|e| AppError::Internal(format!("init factory ddl: {e}")))?;
    ensure_column(conn, "crew_sessions", "rev", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(conn, "crew_sessions", "max_rounds", "INTEGER NOT NULL DEFAULT 3")?;
    ensure_column(conn, "crew_sessions", "gate", "TEXT")?;
    ensure_column(conn, "crew_sessions", "stop_reason", "TEXT")?;
    // Chỉ thêm cột nullable: bản cũ vẫn đọc và ghi được khi lùi phiên bản.
    ensure_column(conn, "crew_sessions", "plan_json", "TEXT")?;
    ensure_column(conn, "crew_sessions", "plan_locked_at", "INTEGER")?;
    ensure_column(conn, "crew_sessions", "crew_json", "TEXT")?;
    ensure_column(conn, "crew_sessions", "deliver_approved_at", "INTEGER")?;
    // 0.47.1: hai phòng Trao đổi / Factory. Không đụng `threads.kind` hay `parent_thread_id`.
    ensure_column(conn, "threads", "workflow", "TEXT NOT NULL DEFAULT 'chat'")?;
    ensure_column(conn, "crew_sessions", "source_thread_id", "TEXT")?;
    ensure_column(conn, "crew_sessions", "source_seq", "INTEGER")?;
    ensure_column(conn, "crew_sessions", "plan_snapshot_path", "TEXT")?;
    conn.execute_batch("CREATE INDEX IF NOT EXISTS crew_sessions_by_source ON crew_sessions(source_thread_id)")
        .map_err(|e| AppError::Internal(format!("init factory index: {e}")))?;
    // `crew::init` chạy trước nên `crew_sessions` chắc chắn đã có.
    conn.execute_batch(ADOPT_FACTORY_THREADS)
        .map_err(|e| AppError::Internal(format!("chuyển Thread sang Factory: {e}")))
}
