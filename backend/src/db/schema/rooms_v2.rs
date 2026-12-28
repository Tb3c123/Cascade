//! Schema v2 của Teams Room (Issue, Agent, Run, Artifact) và di trú `team_tasks` sang `team_issues`.
use super::columns::ensure_column;
use crate::error::AppError;
use rusqlite::Connection;

const DDL: &str = "
CREATE TABLE IF NOT EXISTS team_issues (
  id TEXT PRIMARY KEY,
  room_id TEXT NOT NULL REFERENCES team_rooms(id) ON DELETE CASCADE,
  seq_no INTEGER NOT NULL,
  title TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'todo' CHECK (status IN ('backlog','todo','in_progress','in_review','done')),
  priority TEXT NOT NULL DEFAULT 'medium' CHECK (priority IN ('urgent','high','medium','low')),
  assignee_member_id TEXT NOT NULL DEFAULT '',
  assignee_agent_id TEXT NOT NULL DEFAULT '',
  assignee_label TEXT NOT NULL DEFAULT '',
  created_by TEXT NOT NULL DEFAULT '',
  external_ref TEXT NOT NULL DEFAULT '',
  branch TEXT NOT NULL DEFAULT '',
  report_url TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  UNIQUE(room_id, seq_no)
);
CREATE TABLE IF NOT EXISTS team_agents (
  id TEXT PRIMARY KEY,
  room_id TEXT NOT NULL REFERENCES team_rooms(id) ON DELETE CASCADE,
  owner_member_id TEXT NOT NULL,
  name TEXT NOT NULL,
  role TEXT NOT NULL DEFAULT 'dev',
  cli_label TEXT NOT NULL DEFAULT 'claude',
  enabled INTEGER NOT NULL DEFAULT 1,
  created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS team_local_agents (
  agent_id TEXT PRIMARY KEY,
  room_ref TEXT NOT NULL,
  workspace_id TEXT NOT NULL DEFAULT '',
  cli TEXT NOT NULL DEFAULT 'claude',
  tier TEXT NOT NULL DEFAULT 'balanced',
  execution_mode TEXT NOT NULL DEFAULT 'auto',
  instructions TEXT NOT NULL DEFAULT '',
  skills_json TEXT NOT NULL DEFAULT '[]',
  auto_claim INTEGER NOT NULL DEFAULT 0,
  daily_limit INTEGER NOT NULL DEFAULT 20
);
CREATE TABLE IF NOT EXISTS team_issue_runs (
  id TEXT PRIMARY KEY,
  issue_id TEXT NOT NULL REFERENCES team_issues(id) ON DELETE CASCADE,
  room_id TEXT NOT NULL REFERENCES team_rooms(id) ON DELETE CASCADE,
  agent_id TEXT NOT NULL,
  requested_by TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued','running','completed','failed','cancelled')),
  lease_until INTEGER,
  cancel_requested INTEGER NOT NULL DEFAULT 0,
  progress_json TEXT NOT NULL DEFAULT '[]',
  summary TEXT NOT NULL DEFAULT '',
  branch TEXT NOT NULL DEFAULT '',
  artifact_id TEXT NOT NULL DEFAULT '',
  error TEXT NOT NULL DEFAULT '',
  thread_id TEXT NOT NULL DEFAULT '',
  run_id TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  started_at INTEGER,
  finished_at INTEGER
);
CREATE TABLE IF NOT EXISTS team_local_runs (
  run_id TEXT PRIMARY KEY,
  room_ref TEXT NOT NULL,
  thread_id TEXT NOT NULL,
  content_hash TEXT NOT NULL,
  approved_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS team_artifacts (
  id TEXT PRIMARY KEY,
  room_id TEXT NOT NULL REFERENCES team_rooms(id) ON DELETE CASCADE,
  issue_id TEXT NOT NULL DEFAULT '',
  run_id TEXT NOT NULL DEFAULT '',
  title TEXT NOT NULL,
  html TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS team_peer_inbox (
  run_id TEXT PRIMARY KEY, joined_room_id TEXT NOT NULL, room_id TEXT NOT NULL, room_name TEXT NOT NULL,
  host_url TEXT NOT NULL, issue_id TEXT NOT NULL, issue_code TEXT NOT NULL, title TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '', branch TEXT NOT NULL DEFAULT '', requested_by TEXT NOT NULL DEFAULT '',
  agent_id TEXT NOT NULL, content_hash TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','approved','dismissed')),
  fetched_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS team_issue_runs_room ON team_issue_runs(room_id, created_at);
CREATE INDEX IF NOT EXISTS team_messages_issue ON team_messages(room_id, issue_id);
";

fn err(e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("di trú phòng nhóm: {e}"))
}

pub fn init(conn: &Connection) -> Result<(), AppError> {
    ensure_column(conn, "team_rooms", "issue_prefix", "TEXT NOT NULL DEFAULT 'TSK'")?;
    ensure_column(conn, "team_rooms", "issue_seq", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(conn, "team_messages", "issue_id", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column(conn, "team_messages", "kind", "TEXT NOT NULL DEFAULT 'chat'")?;
    ensure_column(conn, "team_members", "revoked_at", "INTEGER")?;
    conn.execute_batch(DDL).map_err(err)?;
    // Mặc định 1: Issue có từ trước không rõ ai viết nên coi như của máy khác (hạn chế quyền).
    ensure_column(conn, "team_issues", "external_content", "INTEGER NOT NULL DEFAULT 1")?;
    ensure_column(conn, "team_issue_runs", "content_hash", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column(conn, "team_issue_runs", "note", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column(conn, "team_local_runs", "agent_id", "TEXT NOT NULL DEFAULT ''")?;
    migrate_tasks(conn)
}

/// Chép việc cũ chưa có trong `team_issues` (theo `id`), đánh số nối tiếp theo từng phòng.
fn migrate_tasks(conn: &Connection) -> Result<(), AppError> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    tx.execute_batch(
        "INSERT INTO team_issues (id, room_id, seq_no, title, status, assignee_label, branch,
           report_url, created_at, updated_at)
         SELECT t.id, t.room_id,
           r.issue_seq + ROW_NUMBER() OVER (PARTITION BY t.room_id ORDER BY t.created_at, t.rowid),
           t.title, CASE t.status WHEN 'doing' THEN 'in_progress' ELSE t.status END,
           t.assignee, t.branch, t.report_url, t.created_at, t.updated_at
         FROM team_tasks t JOIN team_rooms r ON r.id = t.room_id
         WHERE NOT EXISTS (SELECT 1 FROM team_issues i WHERE i.id = t.id);
         UPDATE team_rooms SET issue_seq = MAX(issue_seq,
           COALESCE((SELECT MAX(seq_no) FROM team_issues i WHERE i.room_id = team_rooms.id), 0));",
    )
    .map_err(err)?;
    tx.commit().map_err(err)
}
