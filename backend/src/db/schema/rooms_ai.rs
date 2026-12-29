//! Teams AI 2 tầng (0.42): presence, `hold` của ping, chính sách AI cục bộ và sổ cái lượt tự động.
//! Không đổi CHECK cũ: máy 0.41 vẫn đọc được dữ liệu của máy 0.42 và ngược lại.
use crate::db::schema::columns::ensure_column;
use crate::error::AppError;
use rusqlite::Connection;

const COLUMNS: &[(&str, &str, &str)] = &[
    ("team_members", "presence", "TEXT NOT NULL DEFAULT 'online'"),
    ("team_members", "ai_mode", "TEXT NOT NULL DEFAULT 'manual'"),
    ("team_members", "runtime_seen_at", "INTEGER"),
    ("team_rooms", "ai_halted_at", "INTEGER"),
    ("team_rooms", "ai_halted_by", "TEXT"),
    // `plan_ready` | `limit` | `stopped`; NULL = không giữ.
    ("team_messages", "hold", "TEXT"),
    ("team_peer_pings", "sender_member_id", "TEXT NOT NULL DEFAULT ''"),
    ("team_peer_pings", "channel_id", "TEXT NOT NULL DEFAULT ''"),
    ("team_peer_pings", "hold", "TEXT"),
    ("team_peer_pings", "plan_thread_id", "TEXT"),
    ("team_peer_pings", "plan_hash", "TEXT"),
    ("team_peer_pings", "plan_head", "TEXT"),
    // Phía Member: phòng đang bị dừng AI (theo lần kéo cuối).
    ("team_joined_rooms", "ai_halted_at", "INTEGER"),
    ("team_ai_policy", "enabled_at", "INTEGER NOT NULL DEFAULT 0"),
    ("team_ai_ledger", "run_id", "TEXT NOT NULL DEFAULT ''"),
];

// Các bảng chỉ nằm trên máy chạy AI, không gửi đi máy khác. `host_url` rỗng = máy này là Host.
const DDL: &str = "
CREATE TABLE IF NOT EXISTS team_ai_policy (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  presence TEXT NOT NULL DEFAULT 'online',
  away_plan INTEGER NOT NULL DEFAULT 0,
  paused INTEGER NOT NULL DEFAULT 0,
  enabled_since_seq INTEGER NOT NULL DEFAULT 0,
  daily_budget INTEGER NOT NULL DEFAULT 20,
  soft_limit INTEGER NOT NULL DEFAULT 5,
  hard_cap INTEGER NOT NULL DEFAULT 12,
  fail_streak INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL DEFAULT 0
);
INSERT OR IGNORE INTO team_ai_policy (id) VALUES (1);
CREATE TABLE IF NOT EXISTS team_ai_ledger (
  host_url TEXT NOT NULL,
  room_id TEXT NOT NULL,
  msg_id TEXT NOT NULL,
  channel_id TEXT NOT NULL DEFAULT '',
  sender_member_id TEXT NOT NULL DEFAULT '',
  state TEXT NOT NULL,
  thread_id TEXT NOT NULL DEFAULT '',
  plan_hash TEXT NOT NULL DEFAULT '',
  started_at INTEGER NOT NULL,
  finished_at INTEGER,
  error TEXT NOT NULL DEFAULT '',
  PRIMARY KEY (host_url, room_id, msg_id)
);
CREATE TABLE IF NOT EXISTS team_ai_marks (
  host_url TEXT NOT NULL,
  room_id TEXT NOT NULL,
  seq INTEGER NOT NULL,
  PRIMARY KEY (host_url, room_id)
);
";

pub fn init(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(DDL).map_err(|e| AppError::Internal(format!("init Teams AI: {e}")))?;
    for (table, column, ty) in COLUMNS {
        ensure_column(conn, table, column, ty)?;
    }
    Ok(())
}
