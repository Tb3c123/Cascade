//! DDL cho Bàn tròn (Crew): phiên, thành viên, tin nhắn giữa các ghế.
use crate::error::AppError;
use rusqlite::Connection;

const CREW_DDL: &str = "
CREATE TABLE IF NOT EXISTS crew_sessions (
  id TEXT PRIMARY KEY,
  thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
  title TEXT NOT NULL,
  mode TEXT NOT NULL DEFAULT 'crew',
  status TEXT NOT NULL DEFAULT 'proposed'
    CHECK (status IN ('proposed','active','done','cancelled')),
  reason TEXT NOT NULL DEFAULT '',
  est_rounds INTEGER NOT NULL DEFAULT 6,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS crew_sessions_by_thread ON crew_sessions(thread_id, created_at DESC);
CREATE TABLE IF NOT EXISTS crew_members (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES crew_sessions(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  role TEXT NOT NULL,
  cli TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT 'standby'
    CHECK (state IN ('working','standby','done','error')),
  worktree_branch TEXT,
  thinking_summary TEXT NOT NULL DEFAULT '',
  updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS crew_members_by_session ON crew_members(session_id);
CREATE TABLE IF NOT EXISTS crew_messages (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES crew_sessions(id) ON DELETE CASCADE,
  seq INTEGER NOT NULL,
  from_name TEXT NOT NULL,
  to_name TEXT NOT NULL,
  kind TEXT NOT NULL
    CHECK (kind IN ('assign','handoff','bugfix','escalate','thinking','done')),
  round_no INTEGER NOT NULL DEFAULT 1,
  content TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS crew_messages_by_session ON crew_messages(session_id, seq);
";

pub fn init(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(CREW_DDL)
        .map_err(|e| AppError::Internal(format!("init crew ddl: {e}")))
}
