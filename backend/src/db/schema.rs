//! Idempotent SQLite DDL for auth, threads, native sessions, usage, and orchestrator.
use crate::error::AppError;
use rusqlite::Connection;
mod crew;
mod shares;
const CORE_DDL: &str = "
CREATE TABLE IF NOT EXISTS auth_config (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  password_hash TEXT NOT NULL,
  totp_secret_enc BLOB NOT NULL,
  totp_enabled INTEGER NOT NULL DEFAULT 0 CHECK (totp_enabled IN (0,1)),
  last_totp_step INTEGER,
  created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS sessions (
  token_hash TEXT PRIMARY KEY,
  csrf_hash TEXT NOT NULL,
  stage TEXT NOT NULL CHECK (stage IN ('totp','active')),
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS sessions_expires ON sessions(expires_at);
CREATE TABLE IF NOT EXISTS login_attempts (
  scope TEXT PRIMARY KEY,
  failures INTEGER NOT NULL DEFAULT 0 CHECK (failures >= 0),
  window_started_at INTEGER NOT NULL,
  locked_until INTEGER
);
CREATE TABLE IF NOT EXISTS orchestrator_settings (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  config_json TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);
";
const CHAT_DDL: &str = "
CREATE TABLE IF NOT EXISTS threads (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  workspace_id TEXT,
  workspace_path TEXT,
  execution_mode TEXT NOT NULL DEFAULT 'auto'
    CHECK (execution_mode IN ('plan','edit','auto','turbo','request')),
  agent_role TEXT NOT NULL DEFAULT 'free',
  skills_json TEXT NOT NULL DEFAULT '[]',
  preferred_cli TEXT NOT NULL DEFAULT 'auto'
    CHECK (preferred_cli IN ('auto','agy','claude','codex')),
  preferred_tier TEXT NOT NULL DEFAULT 'balanced'
    CHECK (preferred_tier IN ('light','balanced','deep','orchestrator')),
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  kanboard_task_id INTEGER, kanboard_project_id INTEGER
);
CREATE INDEX IF NOT EXISTS threads_updated ON threads(updated_at DESC);
CREATE TABLE IF NOT EXISTS thread_cli_sessions (
  thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
  cli TEXT NOT NULL CHECK (cli IN ('agy','claude','codex')),
  native_id TEXT NOT NULL,
  created_by_app INTEGER NOT NULL CHECK (created_by_app IN (0,1)),
  last_message_seq INTEGER,
  turn_count INTEGER NOT NULL DEFAULT 0 CHECK (turn_count >= 0),
  est_bytes INTEGER NOT NULL DEFAULT 0 CHECK (est_bytes >= 0),
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (thread_id, cli),
  UNIQUE (cli, native_id)
);
CREATE TABLE IF NOT EXISTS messages (
  id TEXT PRIMARY KEY,
  thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
  seq INTEGER NOT NULL,
  run_id TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('user','assistant')),
  cli TEXT CHECK (cli IN ('agy','claude','codex')),
  content TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('pending','streaming','complete','cancelled','failed')),
  created_at INTEGER NOT NULL,
  UNIQUE (thread_id, seq)
);
CREATE UNIQUE INDEX IF NOT EXISTS one_active_run_per_thread
  ON messages(thread_id)
  WHERE role = 'assistant' AND status IN ('pending','streaming');
CREATE TABLE IF NOT EXISTS attachments (
  id TEXT PRIMARY KEY,
  thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
  message_seq INTEGER,
  storage_key TEXT NOT NULL UNIQUE,
  filename TEXT NOT NULL,
  media_type TEXT NOT NULL,
  size_bytes INTEGER NOT NULL CHECK (size_bytes BETWEEN 1 AND 10485760),
  created_at INTEGER NOT NULL,
  FOREIGN KEY (thread_id, message_seq) REFERENCES messages(thread_id, seq) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS attachments_by_message ON attachments(thread_id, message_seq);
CREATE TABLE IF NOT EXISTS quota_snapshots (
  cli TEXT PRIMARY KEY CHECK (cli IN ('agy','claude','codex')),
  observed_at INTEGER,
  cooldown_until INTEGER,
  source TEXT,
  payload_json TEXT
);
CREATE TABLE IF NOT EXISTS cli_usage_events (
  id TEXT PRIMARY KEY,
  cli TEXT NOT NULL CHECK (cli IN ('agy','claude','codex')),
  source TEXT NOT NULL CHECK (source IN ('stream','log')),
  source_key TEXT NOT NULL,
  message_id TEXT REFERENCES messages(id) ON DELETE SET NULL,
  observed_at INTEGER NOT NULL,
  input_tokens INTEGER CHECK (input_tokens >= 0),
  output_tokens INTEGER CHECK (output_tokens >= 0),
  cost_micro_usd INTEGER CHECK (cost_micro_usd >= 0),
  UNIQUE (cli, source, source_key)
);
CREATE INDEX IF NOT EXISTS usage_by_cli_time ON cli_usage_events(cli, observed_at);
";
pub fn init_schema(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(CORE_DDL)
        .map_err(|e| AppError::Internal(format!("init core ddl: {e}")))?;
    conn.execute_batch(CHAT_DDL)
        .map_err(|e| AppError::Internal(format!("init chat ddl: {e}")))?;
    ensure_column(conn, "threads", "parent_thread_id", "TEXT")?;
    ensure_column(conn, "threads", "checkpoint_summary", "TEXT")?;
    ensure_column(conn, "threads", "preferred_model", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column(conn, "threads", "preferred_effort", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column(conn, "thread_cli_sessions", "ctx_hash", "TEXT")?;
    ensure_column(conn, "cli_usage_events", "model", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column(conn, "thread_cli_sessions", "ctx_turn", "INTEGER")?;
    ensure_column(conn, "thread_cli_sessions", "ctx_tokens", "INTEGER")?;
    ensure_column(conn, "threads", "turn_base_head", "TEXT")?;
    ensure_column(conn, "threads", "kanboard_task_id", "INTEGER")?;
    ensure_column(conn, "threads", "kanboard_project_id", "INTEGER")?;
    let _ = conn.execute_batch(
        "UPDATE threads SET preferred_model = 'gemini-4-hydrogen', preferred_effort = 'medium' \
         WHERE preferred_model = '' AND preferred_cli IN ('agy', 'auto');",
    );
    crate::worktree::store::init(conn)?;
    crate::storage::linked_ws::init(conn)?;
    crew::init(conn)?;
    shares::init(conn)?;
    crate::db::ledger_repo::init(conn)
}

fn ensure_column(conn: &Connection, table: &str, column: &str, ty: &str) -> Result<(), AppError> {
    let migrate = || -> rusqlite::Result<()> {
        let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let columns = stmt.query_map([], |r| r.get::<_, String>(1))?;
        for name in columns {
            if name? == column { return Ok(()); }
        }
        conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {ty}"))
    };
    migrate().map_err(|e| AppError::Internal(format!("migrate {table}.{column}: {e}")))
}
