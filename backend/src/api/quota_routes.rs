//! 3-CLI Quota status & refresh endpoints.

use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::Json;
use serde_json::{json, Value};

pub async fn get_quota(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
) -> Result<Json<Value>, AppError> {
    let items = st.quota.get_all(&st.db, &st.config, false).await?;
    Ok(Json(json!({ "items": items })))
}

pub async fn refresh_quota(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
) -> Result<Json<Value>, AppError> {
    let items = st.quota.get_all(&st.db, &st.config, true).await?;
    Ok(Json(json!({ "items": items })))
}

pub async fn get_usage(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
) -> Result<Json<Value>, AppError> {
    let (by_cli, by_model) = st.db.run(crate::db::usage_repo::usage_breakdown).await?;
    Ok(Json(json!({ "by_cli": by_cli, "by_model": by_model })))
}
