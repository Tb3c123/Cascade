//! Bảng Teams Room: phòng, kênh, thành viên, tin nhắn, việc (Host) và phòng đã tham gia (Member).
use crate::error::AppError;
use rusqlite::Connection;

#[path = "rooms_projects.rs"]
mod projects;
#[path = "rooms_attachments.rs"]
mod attachments;
#[path = "rooms_notifications.rs"]
mod notifications;
#[path = "rooms_issue_threads.rs"]
mod issue_threads;
#[path = "rooms_ai.rs"]
mod ai;

const DDL: &str = "
CREATE TABLE IF NOT EXISTS team_rooms (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  workspace_id TEXT,
  host_name TEXT NOT NULL,
  invite_code TEXT NOT NULL,
  invite_expires_at INTEGER NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS team_channels (
  id TEXT PRIMARY KEY,
  room_id TEXT NOT NULL REFERENCES team_rooms(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS team_members (
  id TEXT PRIMARY KEY,
  room_id TEXT NOT NULL REFERENCES team_rooms(id) ON DELETE CASCADE,
  display_name TEXT NOT NULL,
  device_label TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('host','member')),
  token_hash TEXT,
  joined_at INTEGER NOT NULL,
  last_seen_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS team_messages (
  id TEXT PRIMARY KEY,
  room_id TEXT NOT NULL REFERENCES team_rooms(id) ON DELETE CASCADE,
  channel_id TEXT NOT NULL REFERENCES team_channels(id) ON DELETE CASCADE,
  member_id TEXT NOT NULL,
  sender_name TEXT NOT NULL,
  device_label TEXT NOT NULL,
  body TEXT NOT NULL,
  report_url TEXT NOT NULL DEFAULT '',
  branch TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS team_tasks (
  id TEXT PRIMARY KEY,
  room_id TEXT NOT NULL REFERENCES team_rooms(id) ON DELETE CASCADE,
  title TEXT NOT NULL,
  assignee TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'todo' CHECK (status IN ('todo','doing','done')),
  branch TEXT NOT NULL DEFAULT '',
  report_url TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS team_joined_rooms (
  id TEXT PRIMARY KEY,
  host_url TEXT NOT NULL,
  room_id TEXT NOT NULL,
  room_name TEXT NOT NULL,
  member_id TEXT NOT NULL,
  peer_token TEXT NOT NULL,
  display_name TEXT NOT NULL,
  device_label TEXT NOT NULL,
  local_workspace_id TEXT,
  joined_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS team_members_token ON team_members(room_id, token_hash);
CREATE INDEX IF NOT EXISTS team_messages_room ON team_messages(room_id, created_at);
CREATE INDEX IF NOT EXISTS team_tasks_room ON team_tasks(room_id, created_at);
";

pub fn init(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(DDL).map_err(|e| AppError::Internal(format!("init team rooms: {e}")))?;
    super::rooms_v2::init(conn)?;
    super::rooms_chat::init(conn)?;
    projects::init(conn)?;
    issue_threads::init(conn)?;
    ai::init(conn)?;
    attachments::init(conn)?;
    notifications::init(conn)
}
