//! Orchestrator customization settings endpoints (GET / PUT).

use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::orchestrator::settings::{load_settings, save_settings, OrchestratorSettings};
use crate::state::AppState;
use axum::extract::State;
use axum::Json;

pub async fn get_orchestrator(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
) -> Result<Json<OrchestratorSettings>, AppError> {
    let cfg = st.db.run(load_settings).await?;
    Ok(Json(cfg))
}

pub async fn put_orchestrator(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Json(cfg): Json<OrchestratorSettings>,
) -> Result<Json<OrchestratorSettings>, AppError> {
    cfg.validate()?;
    let to_save = cfg.clone();
    st.db.run(move |conn| save_settings(conn, &to_save)).await?;
    Ok(Json(cfg))
}
