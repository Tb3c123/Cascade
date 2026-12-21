//! Endpoints for HomeNas 1:1 workspace discovery, roles, skills, models, native sessions.

use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::state::AppState;
use crate::workspace::{catalog, models, native_sessions, roles, slash};
use axum::extract::{Path, Query, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Debug, Deserialize)]
pub struct SlashQuery {
    pub workspace_id: Option<String>,
    pub cli: Option<String>,
}

pub async fn list_workspaces(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
) -> Result<Json<Value>, AppError> {
    let items = crate::workspace::all_projects(&st).await?;
    Ok(Json(json!({ "items": items })))
}

pub async fn list_workspace_roles(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let linked = st.db.run(crate::storage::linked_ws::list).await?;
    let items = roles::list_roles_with_linked(&st.config, &linked, Some(&id))?;
    Ok(Json(json!({ "items": items })))
}

pub async fn list_skills(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
) -> Result<Json<Value>, AppError> {
    let items = catalog::load_skill_catalog(&st.config)?;
    Ok(Json(json!({ "items": items })))
}

pub async fn get_models(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
) -> Result<Json<Value>, AppError> {
    let cat = models::get_models(&st.models, &st.config, false).await;
    Ok(Json(json!(cat)))
}

pub async fn refresh_models(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
) -> Result<Json<Value>, AppError> {
    let cat = models::get_models(&st.models, &st.config, true).await;
    Ok(Json(json!(cat)))
}

pub async fn list_slash_items(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Query(q): Query<SlashQuery>,
) -> Result<Json<Value>, AppError> {
    let items = slash::discover_slash_items(&st.config, q.workspace_id.as_deref(), q.cli.as_deref());
    Ok(Json(json!({ "items": items })))
}

pub async fn list_native_sessions(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
) -> Result<Json<Value>, AppError> {
    let items = native_sessions::list_native_sessions(&st.config).await;
    Ok(Json(json!({ "items": items })))
}
