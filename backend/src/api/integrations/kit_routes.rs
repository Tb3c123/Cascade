//! Nguồn kiến thức: xem trạng thái, cập nhật từ GitHub, commit thay đổi trong kit.

use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::kit::{self, actions};
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct StatusQuery { #[serde(default)] fetch: bool }

#[derive(Deserialize)]
pub struct CommitReq { message: String, #[serde(default = "yes")] push: bool }

fn yes() -> bool { true }

pub async fn get_status(State(st): State<AppState>, AuthSession(_): AuthSession, Query(q): Query<StatusQuery>) -> Result<Json<Value>, AppError> {
    let s = kit::status(&st.config, q.fetch).await?;
    let blocker = (s.behind > 0).then(|| actions::update_blocker(&s)).flatten();
    Ok(Json(json!({ "status": s, "update_blocker": blocker })))
}

pub async fn post_update(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    Ok(Json(json!(actions::update(&st.config).await?)))
}

pub async fn post_commit(State(st): State<AppState>, AuthSession(_): AuthSession, Json(req): Json<CommitReq>) -> Result<Json<Value>, AppError> {
    Ok(Json(json!(actions::commit(&st.config, &req.message, req.push).await?)))
}
