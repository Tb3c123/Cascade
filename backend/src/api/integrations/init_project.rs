//! Internal endpoint for project_loader/scaffold.py to auto-init Lead thread.
use crate::auth::{random_hex, unix_now};
use crate::db::thread_repo::{self, ThreadRow};
use crate::error::AppError;
use crate::state::AppState;
use crate::workspace::discovery::discover_projects;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use rusqlite::OptionalExtension;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;

#[derive(Deserialize)]
pub struct EnsureLeadReq {
    pub workspace_id: String,
    pub title: Option<String>,
    pub agent_role: Option<String>,
}

pub async fn ensure_lead(
    State(st): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<EnsureLeadReq>,
) -> Result<Json<Value>, AppError> {
    let tok = headers.get("x-internal-token").and_then(|v| v.to_str().ok()).unwrap_or("");
    if tok != st.internal_token {
        return Err(AppError::Unauthorized("Invalid internal token".into()));
    }
    let ws = req.workspace_id.trim().to_lowercase();
    if ws.is_empty() || ws.contains('/') || ws.contains("..") {
        return Err(AppError::BadRequest("workspace_id không hợp lệ".into()));
    }
    let ws_q = ws.clone();
    let existing = st.db.run(move |conn| {
        conn.query_row("SELECT id FROM threads WHERE workspace_id = ?1 AND archived_at IS NULL ORDER BY updated_at DESC LIMIT 1", [&ws_q], |r| r.get::<_, String>(0))
            .optional()
            .map_err(|e| AppError::Internal(e.to_string()))
    }).await?;
    if let Some(tid) = existing {
        return Ok(Json(json!({ "ok": true, "created": false, "thread_id": tid })));
    }
    let dir = discover_projects(&st.config.workspace_root).unwrap_or_default()
        .into_iter().find(|w| w.id == ws).map(|w| w.dir)
        .unwrap_or_else(|| st.config.workspace_root.join(&ws));
    let title = req.title.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| format!("[{ws}] Lead"));
    let role = req.agent_role.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "dev-pm-lead".into());
    let row = new_thread(ws, &dir, title, role)?;
    let id = row.id.clone();
    st.db.run(move |conn| thread_repo::create_thread(conn, &row)).await?;
    Ok(Json(json!({ "ok": true, "created": true, "thread_id": id })))
}

/// Chat mặc định của một dự án khi chính Cascade (không phải người dùng) tạo nó.
pub fn new_thread(ws: String, dir: &Path, title: String, agent_role: String) -> Result<ThreadRow, AppError> {
    let now = unix_now();
    Ok(ThreadRow {
        id: format!("thr_{}", random_hex::<8>()?),
        title,
        workspace_id: Some(ws),
        workspace_path: Some(dir.to_string_lossy().to_string()),
        execution_mode: "auto".into(),
        agent_role,
        skills: vec![],
        preferred_cli: "agy".into(),
        preferred_tier: "balanced".into(),
        preferred_model: "gemini-4-hydrogen".into(),
        preferred_effort: "medium".into(),
        parent_thread_id: None,
        checkpoint_summary: None,
        worktree_branch: None,
        created_at: now,
        updated_at: now,
        kanboard_task_id: None, kanboard_project_id: None, is_remote_run: false,
        kind: "personal".into(), archived_at: None, pinned_at: None, workflow: "chat".into(),
    })
}
