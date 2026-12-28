//! Nguồn kiến thức: trạng thái tự cập nhật (không lộ Git), thư viện và đồng bộ luật dự án.

use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::kit::{auto, library, projects, state};
use crate::state::AppState;
use axum::extract::State;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct AutoReq { enabled: bool }

/// Chỉ đọc trạng thái đã lưu, không fetch mạng.
pub async fn get_status(State(st): State<AppState>, AuthSession(_): AuthSession) -> Json<state::KitUpdate> {
    Json(state::load(&st.config))
}

pub async fn post_auto(State(st): State<AppState>, AuthSession(_): AuthSession, Json(req): Json<AutoReq>) -> Result<Json<state::KitUpdate>, AppError> {
    Ok(Json(state::modify(&st.config, |s| s.auto = req.enabled)?))
}

pub async fn post_update(State(st): State<AppState>, AuthSession(_): AuthSession) -> Json<auto::Checked> {
    Json(auto::check_now(&st).await)
}

pub async fn get_projects(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    Ok(Json(json!(projects::projects(&st.config, false).await?)))
}

pub async fn post_sync(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    let report = projects::projects(&st.config, true).await?;
    state::modify(&st.config, |s| s.sync_error = None)?;
    Ok(Json(json!(report)))
}

pub async fn get_library(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    Ok(Json(json!(library::library(&st.config)?)))
}
