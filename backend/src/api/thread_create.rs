//! Kiểm tra và tạo Thread mới, dùng chung cho REST và lịch chạy.
use crate::auth::{random_hex, unix_now};
use crate::db::thread_repo::ThreadRow;
use crate::error::AppError;
use crate::{state::AppState, workspace::{catalog, roles}};
use serde::Deserialize;

#[derive(Default, Deserialize)]
pub struct CreateThreadReq {
    pub title: String,
    pub workspace_id: Option<String>,
    pub execution_mode: Option<String>,
    pub agent_role: Option<String>,
    pub skills: Option<Vec<String>>,
    pub preferred_cli: Option<String>,
    pub preferred_tier: Option<String>,
    pub preferred_model: Option<String>,
    pub preferred_effort: Option<String>,
    pub worktree: Option<bool>,
    pub kanboard_task_id: Option<i64>,
    pub kanboard_project_id: Option<i64>,
    /// Phòng của Thread: `chat` (mặc định) hoặc `factory`.
    pub workflow: Option<String>,
    /// Chỉ mã máy chủ đặt được, không nhận từ REST.
    #[serde(skip)]
    pub is_remote_run: bool,
    /// Loại chat, rỗng = `personal`; chỉ mã máy chủ đặt được.
    #[serde(skip)]
    pub kind: String,
    /// `Some` = chat Teams: worktree tách từ `origin/<nhánh>`; chỉ mã máy chủ đặt được.
    #[serde(skip)]
    pub base_branch: Option<String>,
}

pub fn validate_mode(mode: &str) -> Result<(), AppError> {
    match mode {
        "plan" | "edit" | "auto" | "turbo" => Ok(()),
        "request" => Err(AppError::NotImplemented(
            "Chế độ 'request' 2 chiều được đặt chỗ cho bản sau MVP.".into(),
        )),
        _ => Err(AppError::BadRequest(format!("execution_mode không hợp lệ: {mode}"))),
    }
}

pub fn validate_cli_pref(cli: &str, tier: &str) -> Result<(), AppError> {
    if !matches!(cli, "auto" | "agy" | "claude" | "codex") {
        return Err(AppError::BadRequest(format!("preferred_cli không hợp lệ: {cli}")));
    }
    if !matches!(tier, "light" | "balanced" | "deep" | "orchestrator") {
        return Err(AppError::BadRequest(format!("preferred_tier không hợp lệ: {tier}")));
    }
    Ok(())
}

fn parse_workflow(value: Option<String>) -> Result<String, AppError> {
    match value.as_deref() {
        None | Some("chat") => Ok("chat".into()),
        Some("factory") => Ok("factory".into()),
        Some(other) => Err(AppError::BadRequest(format!("workflow không hợp lệ: {other}"))),
    }
}

/// Lịch chạy, Teams, peer: tạo xong worktree rồi mới trả về.
pub async fn create_row(st: &AppState, req: CreateThreadReq) -> Result<ThreadRow, AppError> {
    let (want, base) = (req.worktree.unwrap_or(false), req.base_branch.clone());
    let row = build_row(st, req).await?;
    crate::worktree::api::create_with(st, row, want, base).await
}

/// REST: chat trên nhánh riêng trả về ngay, worktree được tạo nền.
pub async fn create_row_rest(st: &AppState, req: CreateThreadReq) -> Result<ThreadRow, AppError> {
    if req.worktree != Some(true) {
        return create_row(st, req).await;
    }
    let row = build_row(st, req).await?;
    crate::worktree::prepare::create_background(st, row).await
}

async fn build_row(st: &AppState, req: CreateThreadReq) -> Result<ThreadRow, AppError> {
    let title = req.title.trim();
    if title.is_empty() {
        return Err(AppError::BadRequest("Tiêu đề Thread không được để trống.".into()));
    }
    let mode = req.execution_mode.unwrap_or_else(|| "auto".into());
    validate_mode(&mode)?;
    let cli = req.preferred_cli.unwrap_or_else(|| "auto".into());
    let tier = req.preferred_tier.unwrap_or_else(|| "balanced".into());
    validate_cli_pref(&cli, &tier)?;
    let workflow = parse_workflow(req.workflow)?;

    let id = format!("thr_{}", random_hex::<8>()?);
    let linked = st.db.run(crate::storage::linked_ws::list).await?;
    let (ws_id, cwd) = crate::workspace::resolve_workspace_cwd_with_linked(&st.config, &linked, req.workspace_id.as_deref(), &id)?;
    let avail_roles = roles::list_roles_with_linked(&st.config, &linked, ws_id.as_deref())?;
    let role = req
        .agent_role
        .unwrap_or_else(|| avail_roles.first().map(|r| r.id.clone()).unwrap_or_else(|| "free".into()));
    let cat = crate::skills::selectable(&st.config)?;
    let skills = catalog::validate_skills(&req.skills.unwrap_or_default(), &cat)?;
    let now = unix_now();
    Ok(ThreadRow {
        id,
        title: title.to_string(),
        workspace_id: ws_id,
        workspace_path: Some(cwd.to_string_lossy().to_string()),
        execution_mode: mode,
        agent_role: role,
        skills,
        preferred_cli: cli.clone(),
        preferred_tier: tier,
        preferred_model: req.preferred_model.unwrap_or_else(|| if matches!(cli.as_str(), "agy" | "auto") { "gemini-4-hydrogen".into() } else { String::new() }),
        preferred_effort: req.preferred_effort.unwrap_or_else(|| "medium".into()),
        parent_thread_id: None,
        checkpoint_summary: None,
        worktree_branch: None,
        created_at: now,
        updated_at: now,
        kanboard_task_id: req.kanboard_task_id,
        kanboard_project_id: req.kanboard_project_id,
        is_remote_run: req.is_remote_run,
        kind: Some(req.kind).filter(|k| !k.is_empty()).unwrap_or_else(|| "personal".into()),
        archived_at: None,
        pinned_at: None, workflow,
    })
}
