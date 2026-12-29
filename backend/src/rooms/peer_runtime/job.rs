//! Mở Thread cục bộ cho một việc của phòng; `team_local_runs` được ghi trước khi CLI chạy.
use crate::api::rooms::work::launch::is_repo;
use crate::api::thread_create::{create_row, validate_cli_pref, validate_mode, CreateThreadReq};
use crate::auth::unix_now;
use crate::db::rooms::err;
use crate::db::thread_repo::ThreadRow;
use crate::error::AppError;
use crate::orchestrator::turn_start::{start_turn, TurnReq};
use crate::rooms::issue_thread::{resolve_or_create, Scope};
use crate::rooms::git_target::head;
use crate::state::AppState;
use rusqlite::params;
use serde::Deserialize;

/// Lựa chọn của chủ máy chạy việc.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct RunOpts {
    pub workspace_id: Option<String>,
    pub cli: Option<String>,
    pub execution_mode: Option<String>,
}

#[derive(Default)]
pub struct Task {
    pub title: String,
    pub workspace_id: Option<String>,
    pub cli: String,
    pub tier: Option<String>,
    pub mode: String,
    /// Việc đến từ máy khác: không nhận token nội bộ và thư mục dùng chung.
    pub remote: bool,
    /// `@ping`; còn lại là việc của Issue.
    pub ping: bool,
    /// Nhánh gốc Git của phòng/dự án.
    pub base: String,
    /// Việc của một Issue: dùng lại chat theo khóa. `None` thì luôn mở chat mới.
    pub issue: Option<Scope>,
}

/// Dòng `team_local_runs` gắn lượt cục bộ với việc của phòng.
pub struct Record {
    /// Mã lượt trên Host, hoặc mã riêng cho từng lần thử một `@ping`.
    pub key: String,
    pub room_ref: String,
    pub content_hash: String,
    pub agent_id: String,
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
    let scope = task.issue.filter(|s| !s.issue_id.is_empty());
    let req = CreateThreadReq {
        title: task.title.chars().take(120).collect(),
        workspace_id: task.workspace_id,
        execution_mode: Some(task.mode),
        preferred_cli: Some(task.cli),
        preferred_tier: task.tier,
        preferred_model: Some(String::new()),
        preferred_effort: Some(String::new()),
        worktree: Some(worktree),
        is_remote_run: task.remote,
        kind: if task.ping { "team_ping" } else { "team_issue" }.into(),
        base_branch: Some(task.base),
        ..CreateThreadReq::default()
    };
    match scope {
        Some(scope) => resolve_or_create(st, &scope, req).await,
        None => create_row(st, req).await,
    }
}

/// Mở Thread rồi ghi `team_local_runs`: lỗi ghi CSDL thì chưa có CLI nào chạy mồ côi.
pub async fn prepare(st: &AppState, task: Task, record: Record) -> Result<ThreadRow, AppError> {
    let thread = open(st, task).await?;
    let tid = thread.id.clone();
    st.db.run(move |c| {
        let sql = "INSERT OR REPLACE INTO team_local_runs (run_id, room_ref, thread_id, content_hash, approved_at, agent_id) VALUES (?1,?2,?3,?4,?5,?6)";
        c.execute(sql, params![record.key, record.room_ref, tid, record.content_hash, unix_now(), record.agent_id]).map_err(err)
    }).await?;
    Ok(thread)
}

/// Gửi lời giao việc vào Thread đã chuẩn bị.
pub async fn run(st: &AppState, thread: ThreadRow, prompt: String) -> Result<Started, AppError> {
    let (_, start_head) = head(thread.workspace_path.as_deref().unwrap_or("")).await;
    let turn = start_turn(st.clone(), thread.id.clone(), TurnReq { content: prompt, ..TurnReq::default() }).await?;
    Ok(Started { thread_id: thread.id, run_id: turn.run_id, branch: thread.worktree_branch.unwrap_or_default(), start_head })
}

pub async fn start(st: &AppState, task: Task, record: Record, prompt: String) -> Result<Started, AppError> {
    let thread = prepare(st, task, record).await?;
    run(st, thread, prompt).await
}
