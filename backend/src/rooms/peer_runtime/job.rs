//! Mở Thread cục bộ cho một việc tự nhận hoặc một `@ping`; mặc định để Orchestrator tự chọn CLI.
use crate::api::rooms::work::launch::is_repo;
use crate::api::thread_create::{create_row, validate_cli_pref, validate_mode, CreateThreadReq};
use crate::db::thread_repo::ThreadRow;
use crate::error::AppError;
use crate::orchestrator::turn_start::{start_turn, TurnReq};
use crate::rooms::git_target::head;
use crate::state::AppState;
use serde::Deserialize;

/// Lựa chọn của chủ máy chạy việc.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct RunOpts {
    pub workspace_id: Option<String>,
    pub cli: Option<String>,
    pub execution_mode: Option<String>,
}

pub struct Task {
    pub title: String,
    pub workspace_id: Option<String>,
    pub cli: String,
    pub mode: String,
    /// Việc đến từ máy khác: không nhận token nội bộ và thư mục dùng chung.
    pub remote: bool,
}

pub struct Started {
    pub thread_id: String,
    pub run_id: String,
    pub branch: String,
    /// HEAD trước khi chạy, để biết lượt này có commit mới hay không.
    pub start_head: String,
}

impl RunOpts {
    /// Kiểm tra trước khi giữ chỗ việc trên Host; trả `(cli, chế độ)`.
    pub async fn check(&self, st: &AppState, default_mode: &str) -> Result<(String, String), AppError> {
        let cli = self.cli.clone().filter(|v| !v.is_empty()).unwrap_or_else(|| "auto".into());
        let mode = self.execution_mode.clone().filter(|v| !v.is_empty()).unwrap_or_else(|| default_mode.into());
        validate_cli_pref(&cli, "balanced")?;
        validate_mode(&mode)?;
        is_repo(st, self.workspace_id.as_deref()).await?;
        Ok((cli, mode))
    }
}

pub async fn open(st: &AppState, task: Task) -> Result<ThreadRow, AppError> {
    let worktree = is_repo(st, task.workspace_id.as_deref()).await?;
    create_row(st, CreateThreadReq {
        title: task.title.chars().take(120).collect(),
        workspace_id: task.workspace_id,
        execution_mode: Some(task.mode),
        preferred_cli: Some(task.cli),
        preferred_model: Some(String::new()),
        preferred_effort: Some(String::new()),
        worktree: Some(worktree),
        is_remote_run: task.remote,
        ..CreateThreadReq::default()
    })
    .await
}

pub async fn start(st: &AppState, task: Task, prompt: String) -> Result<Started, AppError> {
    let thread = open(st, task).await?;
    let (_, start_head) = head(thread.workspace_path.as_deref().unwrap_or("")).await;
    let turn = start_turn(st.clone(), thread.id.clone(), TurnReq { content: prompt, ..TurnReq::default() }).await?;
    Ok(Started { thread_id: thread.id, run_id: turn.run_id, branch: thread.worktree_branch.unwrap_or_default(), start_head })
}
