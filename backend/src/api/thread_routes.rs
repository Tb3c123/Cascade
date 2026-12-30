//! Thread CRUD routes (list, create, get). Mutations live in thread_actions.rs, creation in thread_create.rs.

use crate::api::thread_create::{create_row_rest, CreateThreadReq};
use crate::auth::{middleware::AuthSession, unix_now};
use crate::db::{cli_session_repo, thread_repo::{self, Scope, ThreadRow}};
use crate::error::AppError;
use crate::factory::badge;
use crate::{orchestrator::settings::load_settings, session::context_size, state::AppState, worktree::state as wt_state};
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
    let (mut items, pinned, running, states, badges) = st
        .db
        .run(move |conn| {
            let rows = thread_repo::list_threads(conn, scope, q.q.as_deref(), q.cursor, limit)?;
            Ok((rows, thread_repo::list_pinned(conn, scope)?, cli_session_repo::active_run_thread_ids(conn)?, wt_state::all_states(conn)?, badge::all(conn)?))
        })
        .await?;
    let next_cursor = if items.len() > limit {
        items.truncate(limit);
        items.last().and_then(|t| scope.cursor_of(t))
    } else {
        None
    };
    let live = st.runs.live_infos();
    let view = |rows: Vec<ThreadRow>| -> Vec<Value> {
        rows.into_iter()
            .map(|t| {
                let active = running.contains(&t.id);
                let mut v = json!(t);
                v["has_active_run"] = json!(active);
                v["run_info"] = json!(live.get(&t.id).filter(|_| active));
                if let Some(state) = states.get(&t.id) { v["worktree_state"] = json!(state); }
                if let Some(badge) = badges.get(&t.id) { v["factory_badge"] = json!(badge); }
                v
            })
            .collect()
    };
    Ok(Json(json!({ "server_now": unix_now(), "items": view(items), "pinned": view(pinned), "next_cursor": next_cursor })))
}

pub async fn create_thread(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Json(req): Json<CreateThreadReq>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let row = create_row_rest(&st, req).await?;
    let id = row.id.clone();
    let status = st.db.run(move |c| wt_state::status(c, &id)).await?;
    let mut v = json!(row);
    if let Some(s) = status { v["worktree_state"] = json!(s.state); }
    Ok((StatusCode::CREATED, Json(v)))
}

pub async fn get_thread(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let (thread, sessions, run_id, wt) = st
        .db
        .run(move |conn| {
            let t = thread_repo::get_thread(conn, &id)?
                .ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
            let s = context_size::levels_for(conn, &t.id, &load_settings(conn)?.context_guard)?;
            let act = cli_session_repo::active_run_id(conn, &t.id)?;
            let wt = wt_state::status(conn, &t.id)?.map(|w| w.state);
            Ok((t, s, act, wt))
        })
        .await?;
    let mut thread = json!(thread);
    if let Some(state) = wt { thread["worktree_state"] = json!(state); }
    let live = run_id.as_deref().and_then(|r| st.runs.get(r).filter(|c| !c.is_finished()).map(|c| c.info(r)));
    thread["run_info"] = json!(live);
    Ok(Json(json!({ "server_now": unix_now(), "thread": thread, "native_sessions": sessions, "has_active_run": run_id.is_some(), "active_run_id": run_id })))
}
