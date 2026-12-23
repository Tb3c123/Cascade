//! Thread CRUD routes (list, create, get). Mutations live in thread_actions.rs.

use crate::auth::{middleware::AuthSession, random_hex, unix_now};
use crate::db::{cli_session_repo, thread_repo::{self, ThreadRow}};
use crate::error::AppError;
use crate::{orchestrator::settings::load_settings, session::context_size, state::AppState, workspace::{catalog, roles}};
use axum::{extract::{Path, Query, State}, http::StatusCode, Json};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct ListThreadsQuery {
    pub q: Option<String>,
    pub cursor: Option<i64>,
    pub limit: Option<usize>,
}

#[derive(Deserialize)]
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

pub async fn list_threads(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Query(q): Query<ListThreadsQuery>,
) -> Result<Json<Value>, AppError> {
    let limit = q.limit.unwrap_or(40).clamp(1, 100);
    let (mut items, running) = st
        .db
        .run(move |conn| {
            let rows = thread_repo::list_threads(conn, q.q.as_deref(), q.cursor, limit)?;
            Ok((rows, cli_session_repo::active_run_thread_ids(conn)?))
        })
        .await?;
    let next_cursor = if items.len() > limit {
        items.truncate(limit);
        items.last().map(|t| t.updated_at)
    } else {
        None
    };
    let items: Vec<Value> = items
        .into_iter()
        .map(|t| {
            let active = running.contains(&t.id);
            let mut v = json!(t);
            v["has_active_run"] = json!(active);
            v
        })
        .collect();
    Ok(Json(json!({ "items": items, "next_cursor": next_cursor })))
}

pub async fn create_thread(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Json(req): Json<CreateThreadReq>,
) -> Result<(StatusCode, Json<ThreadRow>), AppError> {
    let title = req.title.trim();
    if title.is_empty() {
        return Err(AppError::BadRequest("Tiêu đề Thread không được để trống.".into()));
    }
    let mode = req.execution_mode.unwrap_or_else(|| "auto".into());
    validate_mode(&mode)?;
    let cli = req.preferred_cli.unwrap_or_else(|| "auto".into());
    let tier = req.preferred_tier.unwrap_or_else(|| "balanced".into());
    validate_cli_pref(&cli, &tier)?;

    let id = format!("thr_{}", random_hex::<8>()?);
    let linked = st.db.run(crate::storage::linked_ws::list).await?;
    let (ws_id, cwd) = crate::workspace::resolve_workspace_cwd_with_linked(&st.config, &linked, req.workspace_id.as_deref(), &id)?;
    let avail_roles = roles::list_roles_with_linked(&st.config, &linked, ws_id.as_deref())?;
    let role = req
        .agent_role
        .unwrap_or_else(|| avail_roles.first().map(|r| r.id.clone()).unwrap_or_else(|| "free".into()));
    let cat = catalog::load_skill_catalog(&st.config)?;
    let skills = catalog::validate_skills(&req.skills.unwrap_or_default(), &cat)?;
    let now = unix_now();
    let row = ThreadRow {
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
    };
    let row = crate::worktree::api::create_with(&st, row, req.worktree.unwrap_or(false)).await?;
    Ok((StatusCode::CREATED, Json(row)))
}

pub async fn get_thread(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let (thread, sessions, run_id) = st
        .db
        .run(move |conn| {
            let t = thread_repo::get_thread(conn, &id)?
                .ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
            let s = context_size::levels_for(conn, &t.id, &load_settings(conn)?.context_guard)?;
            let act = cli_session_repo::active_run_id(conn, &t.id)?;
            Ok((t, s, act))
        })
        .await?;
    Ok(Json(json!({ "thread": thread, "native_sessions": sessions, "has_active_run": run_id.is_some(), "active_run_id": run_id })))
}
