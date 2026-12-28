//! Thread updates, safe deletion, message pagination, and native session attach.

use crate::api::thread_create::{validate_cli_pref, validate_mode};
use crate::auth::{middleware::AuthSession, unix_now};
use crate::db::{cli_session_repo, settings_repo, thread_repo::{self, ThreadRow}};
use crate::error::AppError;
use crate::state::AppState;
use crate::workspace::catalog;
use axum::extract::{Path, Query, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct PatchThreadReq {
    pub title: Option<String>,
    pub execution_mode: Option<String>,
    pub agent_role: Option<String>,
    pub skills: Option<Vec<String>>,
    pub preferred_cli: Option<String>,
    pub preferred_tier: Option<String>,
    pub preferred_model: Option<String>,
    pub preferred_effort: Option<String>,
}

#[derive(Deserialize)]
pub struct DeleteQuery {
    pub cleanup_native: Option<bool>,
    pub include_imported: Option<bool>,
    pub discard_branch: Option<bool>,
}

#[derive(Deserialize)]
pub struct AttachSessionReq { pub cli: String, pub native_id: String }

#[derive(Deserialize)]
pub struct MessagesQuery { pub cursor: Option<i64>, pub limit: Option<usize> }

pub async fn patch_thread(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
    Json(req): Json<PatchThreadReq>,
) -> Result<Json<ThreadRow>, AppError> {
    if let Some(m) = &req.execution_mode {
        validate_mode(m)?;
    }
    let cat = if req.skills.is_some() {
        Some(crate::skills::selectable(&st.config)?)
    } else {
        None
    };
    let updated = st
        .db
        .run(move |conn| {
            let mut t = thread_repo::get_thread(conn, &id)?
                .ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
            if let Some(title) = req.title {
                if title.trim().is_empty() {
                    return Err(AppError::BadRequest("Tiêu đề không được rỗng.".into()));
                }
                t.title = title.trim().to_string();
            }
            if let Some(m) = req.execution_mode { t.execution_mode = m; }
            if let Some(r) = req.agent_role { t.agent_role = r; }
            if let Some(s) = req.skills {
                t.skills = catalog::validate_skills(&s, &cat.unwrap_or_default())?;
            }
            if let Some(cli) = req.preferred_cli { t.preferred_cli = cli; }
            if let Some(tier) = req.preferred_tier { t.preferred_tier = tier; }
            if let Some(model) = req.preferred_model { t.preferred_model = model; }
            if let Some(effort) = req.preferred_effort { t.preferred_effort = effort; }
            validate_cli_pref(&t.preferred_cli, &t.preferred_tier)?;
            t.updated_at = unix_now();
            thread_repo::update_thread(conn, &t)?;
            Ok(t)
        })
        .await?;
    Ok(Json(updated))
}

pub async fn delete_thread(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
    Query(q): Query<DeleteQuery>,
) -> Result<Json<Value>, AppError> {
    let cleanup = q.cleanup_native.unwrap_or(true);
    let include_imported = q.include_imported.unwrap_or(false);
    let (cfg, tid) = (st.config.clone(), id.clone());
    st.db.run(move |conn| crate::storage::protect::check_thread(conn, &cfg, &tid)).await?;
    let wt = crate::worktree::api::before_delete(&st, &id, q.discard_branch.unwrap_or(false)).await?;
    let owned = st.db.run(move |conn| {
        let _ = thread_repo::get_thread(conn, &id)?
            .ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
        if cli_session_repo::has_active_run(conn, &id)? {
            return Err(AppError::Conflict("Thread đang chạy, hãy Stop trước khi xóa.".into()));
        }
        let sessions = crate::db::ledger_repo::owned_sessions(conn, &id)?;
        if !cleanup { crate::db::lifecycle_repo::freeze_thread(conn, &id)?; }
        thread_repo::delete_thread(conn, &id)?;
        crate::db::rooms::notifications::delete_for_thread(conn, &id)?;
        Ok(sessions)
    }).await?;
    let report = if cleanup {
        crate::storage::native_cleanup::cleanup_thread_sessions(&st.db, &st.config, &owned, include_imported).await
    } else {
        Default::default()
    };
    let wt_removed = crate::worktree::api::remove_after(&st, wt).await;
    Ok(Json(json!({ "deleted": true, "cleanup": report, "worktree_removed": wt_removed })))
}

pub async fn list_messages(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
    Query(q): Query<MessagesQuery>,
) -> Result<Json<Value>, AppError> {
    let limit = q.limit.unwrap_or(50).clamp(1, 100);
    let (mut items, attachments) = st.db.run(move |conn| {
        let _ = thread_repo::get_thread(conn, &id)?
            .ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
        Ok((settings_repo::list_messages(conn, &id, q.cursor, limit)?, super::attachment_routes::by_message(conn, &id)?))
    }).await?;
    let next_cursor = if items.len() > limit {
        if q.cursor.is_none() { items.remove(0); None } else { items.truncate(limit); items.last().map(|m| m.seq) }
    } else { None };
    items.iter_mut().filter(|m| m.role == "assistant").for_each(|m| m.content = crate::runner::question::normalize_content(&m.content));
    Ok(Json(json!({ "items": items, "next_cursor": next_cursor, "attachments": attachments })))
}

pub async fn attach_session(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
    Json(req): Json<AttachSessionReq>,
) -> Result<Json<Value>, AppError> {
    if !matches!(req.cli.as_str(), "agy" | "claude" | "codex") || req.native_id.trim().is_empty() {
        return Err(AppError::BadRequest("cli hoặc native_id không hợp lệ.".into()));
    }
    let cli = req.cli;
    let nid = req.native_id.trim().to_string();
    st.db.run(move |conn| {
        let _ = thread_repo::get_thread(conn, &id)?
            .ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
        cli_session_repo::attach_cli_session(conn, &id, &cli, &nid, false, unix_now())
    }).await?;
    Ok(Json(json!({ "attached": true, "created_by_app": false })))
}
