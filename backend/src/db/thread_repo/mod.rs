//! SQLite repository for unified threads, native CLI sessions, and messages.

mod kanboard;
pub use kanboard::list_by_kanboard_project;

use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct ThreadRow {
    pub id: String,
    pub title: String,
    pub workspace_id: Option<String>,
    pub workspace_path: Option<String>,
    pub execution_mode: String,
    pub agent_role: String,
    pub skills: Vec<String>,
    pub preferred_cli: String,
    pub preferred_tier: String,
    pub preferred_model: String,
    pub preferred_effort: String,
    pub parent_thread_id: Option<String>,
    pub checkpoint_summary: Option<String>,
    /// Nhánh git riêng khi chat làm trên worktree (đọc từ `thread_worktrees`).
    pub worktree_branch: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub kanboard_task_id: Option<i64>,
    pub kanboard_project_id: Option<i64>,
    /// Run từ máy khác: không cấp token nội bộ, không gắn `shared`.
    pub is_remote_run: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct MessageRow {
    pub id: String,
    pub thread_id: String,
    pub seq: i64,
    pub run_id: String,
    pub role: String,
    pub cli: Option<String>,
    pub content: String,
    pub status: String,
    pub created_at: i64,
}

const SELECT_THREAD: &str = "SELECT id, title, workspace_id, workspace_path, execution_mode, agent_role,
    skills_json, preferred_cli, preferred_tier, created_at, updated_at, parent_thread_id, checkpoint_summary, preferred_model, preferred_effort,
    (SELECT branch FROM thread_worktrees w WHERE w.thread_id = threads.id), kanboard_task_id, kanboard_project_id, is_remote_run
    FROM threads";

fn map_err(ctx: &str, e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("{ctx}: {e}"))
}

fn row_to_thread(r: &rusqlite::Row<'_>) -> rusqlite::Result<ThreadRow> {
    let raw_skills: String = r.get(6)?;
    let skills = serde_json::from_str(&raw_skills).unwrap_or_default();
    Ok(ThreadRow {
        id: r.get(0)?,
        title: r.get(1)?,
        workspace_id: r.get(2)?,
        workspace_path: r.get(3)?,
        execution_mode: r.get(4)?,
        agent_role: r.get(5)?,
        skills,
        preferred_cli: r.get(7)?,
        preferred_tier: r.get(8)?,
        created_at: r.get(9)?,
        updated_at: r.get(10)?,
        parent_thread_id: r.get(11)?,
        checkpoint_summary: r.get(12)?,
        preferred_model: r.get(13)?,
        preferred_effort: r.get(14)?,
        worktree_branch: r.get(15)?,
        kanboard_task_id: r.get(16)?,
        kanboard_project_id: r.get(17)?,
        is_remote_run: r.get(18)?,
    })
}

pub fn create_thread(conn: &Connection, t: &ThreadRow) -> Result<(), AppError> {
    let skills_json = serde_json::to_string(&t.skills).unwrap_or_else(|_| "[]".to_string());
    conn.execute(
        "INSERT INTO threads
         (id, title, workspace_id, workspace_path, execution_mode, agent_role,
          skills_json, preferred_cli, preferred_tier, created_at, updated_at, parent_thread_id, checkpoint_summary, preferred_model, preferred_effort, kanboard_task_id, kanboard_project_id, is_remote_run)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
        params![
            t.id, t.title, t.workspace_id, t.workspace_path, t.execution_mode,
            t.agent_role, skills_json, t.preferred_cli, t.preferred_tier, t.created_at, t.updated_at, t.parent_thread_id, t.checkpoint_summary,
            t.preferred_model, t.preferred_effort, t.kanboard_task_id, t.kanboard_project_id, t.is_remote_run
        ],
    )
    .map_err(|e| map_err("create_thread", e))?;
    Ok(())
}

pub fn get_thread(conn: &Connection, id: &str) -> Result<Option<ThreadRow>, AppError> {
    conn.query_row(
        &format!("{SELECT_THREAD} WHERE id = ?1"),
        params![id],
        row_to_thread,
    )
    .optional()
    .map_err(|e| map_err("get_thread", e))
}

pub fn list_threads(conn: &Connection, query: Option<&str>, cursor: Option<i64>, limit: usize) -> Result<Vec<ThreadRow>, AppError> {
    let q = query.map(|s| format!("%{}%", s.trim())).unwrap_or_default();
    let has_q = !q.is_empty() && q != "%%";
    let cap = (limit.clamp(1, 100) + 1) as i64;
    let cur = cursor.unwrap_or(i64::MAX);
    let mut stmt = conn
        .prepare(&format!(
            "{SELECT_THREAD}
             WHERE updated_at < ?1
               AND (?2 = 0 OR title LIKE ?3 OR COALESCE(workspace_id,'') LIKE ?3
                    OR EXISTS (SELECT 1 FROM messages m WHERE m.thread_id = threads.id AND m.content LIKE ?3))
             ORDER BY updated_at DESC, id DESC LIMIT ?4"
        ))
        .map_err(|e| map_err("prepare list_threads", e))?;
    let flag: i64 = if has_q { 1 } else { 0 };
    let rows = stmt
        .query_map(params![cur, flag, q, cap], row_to_thread)
        .map_err(|e| map_err("query list_threads", e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| map_err("collect list_threads", e))
}

pub fn update_thread(conn: &Connection, t: &ThreadRow) -> Result<(), AppError> {
    let skills_json = serde_json::to_string(&t.skills).unwrap_or_else(|_| "[]".to_string());
    conn.execute(
        "UPDATE threads SET title = ?2, execution_mode = ?3, agent_role = ?4,
         skills_json = ?5, preferred_cli = ?6, preferred_tier = ?7, updated_at = ?8, preferred_model = ?9, preferred_effort = ?10
         WHERE id = ?1",
        params![
            t.id, t.title, t.execution_mode, t.agent_role,
            skills_json, t.preferred_cli, t.preferred_tier, t.updated_at, t.preferred_model, t.preferred_effort
        ],
    )
    .map_err(|e| map_err("update_thread", e))?;
    Ok(())
}

pub fn delete_thread(conn: &Connection, id: &str) -> Result<usize, AppError> {
    conn.execute("DELETE FROM threads WHERE id = ?1", params![id])
        .map_err(|e| map_err("delete_thread", e))
}
