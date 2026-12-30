//! Bản cài mới mở sẵn chat "Main" giới thiệu hệ thống, không gọi model.
use crate::auth::{random_hex, unix_now};
use crate::db::thread_repo::{self, ThreadRow};
use crate::error::AppError;
use rusqlite::{params, Connection};
use std::path::Path;

/// Chỉ tạo khi chưa có hội thoại nào; trả `true` nếu vừa tạo.
pub fn seed(conn: &Connection, workspace_root: &Path, intro: &str) -> Result<bool, AppError> {
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM threads", [], |r| r.get(0))
        .map_err(|e| AppError::Internal(format!("đếm hội thoại: {e}")))?;
    if count > 0 || intro.trim().is_empty() {
        return Ok(false);
    }
    let now = unix_now();
    let thread = ThreadRow {
        id: format!("thr_{}", random_hex::<8>()?),
        title: "Main".into(),
        workspace_id: Some("main".into()),
        workspace_path: Some(workspace_root.join("Main").to_string_lossy().into_owned()),
        execution_mode: "auto".into(),
        agent_role: "main".into(),
        skills: vec![],
        preferred_cli: "auto".into(),
        preferred_tier: "balanced".into(),
        preferred_model: String::new(),
        preferred_effort: String::new(),
        parent_thread_id: None,
        checkpoint_summary: None,
        worktree_branch: None,
        created_at: now,
        updated_at: now,
        kanboard_task_id: None, kanboard_project_id: None, is_remote_run: false,
        kind: "personal".into(), archived_at: None, pinned_at: None, workflow: "chat".into(),
    };
    thread_repo::create_thread(conn, &thread)?;
    conn.execute(
        "INSERT INTO messages (id, thread_id, seq, run_id, role, cli, content, status, created_at)
         VALUES (?1, ?2, 1, 'welcome', 'assistant', NULL, ?3, 'complete', ?4)",
        params![format!("msg_{}", random_hex::<8>()?), thread.id, intro.trim(), now],
    )
    .map_err(|e| AppError::Internal(format!("ghi lời chào: {e}")))?;
    Ok(true)
}
