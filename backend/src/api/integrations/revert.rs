use crate::auth::middleware::AuthSession;
use crate::db::{cli_session_repo, run_repo, thread_repo};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path as FsPath;
use std::process::Command;

#[derive(Deserialize)]
pub struct RevertReq {
    pub seq: i64,
    pub restore_git: Option<bool>,
    pub reset_cli_sessions: Option<bool>,
}

pub async fn revert_thread(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
    Json(req): Json<RevertReq>,
) -> Result<Json<Value>, AppError> {
    let thread_id = id.clone();
    let reset_cli = req.reset_cli_sessions.unwrap_or(true);
    let (deleted, cli_sessions_reset, workspace_path) = st.db.run(move |conn| {
        let t = thread_repo::get_thread(conn, &thread_id)?
            .ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
        if cli_session_repo::has_active_run(conn, &thread_id)? {
            return Err(AppError::Conflict("Thread đang chạy, hãy Stop trước khi revert.".into()));
        }
        let (deleted, reset) = run_repo::revert_from_seq(conn, &thread_id, req.seq, reset_cli)?;
        Ok((deleted, reset, t.workspace_path))
    }).await?;
    let mut git_restored = false;
    if req.restore_git.unwrap_or(false) {
        if let Some(ws) = workspace_path {
            let p = FsPath::new(&ws);
            if p.join(".git").exists() {
                let out = Command::new("git").args(["checkout", "--", "."]).current_dir(p).output()
                    .map_err(|e| AppError::Internal(format!("git checkout: {e}")))?;
                git_restored = out.status.success();
            }
        }
    }
    Ok(Json(json!({ "deleted": deleted, "cli_sessions_reset": cli_sessions_reset, "git_restored": git_restored })))
}
