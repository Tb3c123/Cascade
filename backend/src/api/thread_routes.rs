//! Thread CRUD routes (list, create, get). Mutations live in thread_actions.rs, creation in thread_create.rs.

use crate::api::thread_create::{create_row, CreateThreadReq};
use crate::auth::middleware::AuthSession;
use crate::db::{cli_session_repo, thread_repo::{self, Scope, ThreadRow}};
use crate::error::AppError;
use crate::{orchestrator::settings::load_settings, session::context_size, state::AppState};
use axum::{extract::{Path, Query, State}, http::StatusCode, Json};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct ListThreadsQuery {
    pub q: Option<String>,
    pub cursor: Option<i64>,
    pub limit: Option<usize>,
    pub scope: Option<String>,
}

pub async fn list_threads(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Query(q): Query<ListThreadsQuery>,
) -> Result<Json<Value>, AppError> {
    let limit = q.limit.unwrap_or(40).clamp(1, 100);
    let scope = Scope::parse(q.scope.as_deref())?;
    let (mut items, pinned, running) = st
        .db
        .run(move |conn| {
            let rows = thread_repo::list_threads(conn, scope, q.q.as_deref(), q.cursor, limit)?;
            Ok((rows, thread_repo::list_pinned(conn, scope)?, cli_session_repo::active_run_thread_ids(conn)?))
        })
        .await?;
    let next_cursor = if items.len() > limit {
        items.truncate(limit);
        items.last().map(|t| t.updated_at)
    } else {
        None
    };
    let view = |rows: Vec<ThreadRow>| -> Vec<Value> {
        rows.into_iter()
            .map(|t| {
                let active = running.contains(&t.id);
                let mut v = json!(t);
                v["has_active_run"] = json!(active);
                v
            })
            .collect()
    };
    Ok(Json(json!({ "items": view(items), "pinned": view(pinned), "next_cursor": next_cursor })))
}

pub async fn create_thread(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Json(req): Json<CreateThreadReq>,
) -> Result<(StatusCode, Json<ThreadRow>), AppError> {
    Ok((StatusCode::CREATED, Json(create_row(&st, req).await?)))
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
