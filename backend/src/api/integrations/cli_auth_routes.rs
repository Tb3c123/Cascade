//! Đăng nhập CLI: trạng thái của cả 3 CLI và đăng nhập codex bằng mã thiết bị.
//! claude và agy đăng nhập trong terminal theo điều khoản của nhà cung cấp; ở đây chỉ đọc trạng thái.

use crate::auth::middleware::AuthSession;
use crate::cli_auth::{self, api_key, codex_login};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct StatusQuery { #[serde(default)] force: bool }

#[derive(Deserialize)]
pub struct StartReq { #[serde(default)] confirm: bool }

pub async fn get_status(State(st): State<AppState>, AuthSession(_): AuthSession, Query(q): Query<StatusQuery>) -> Result<Json<Value>, AppError> {
    Ok(Json(json!({ "items": cli_auth::check(&st.config, q.force).await })))
}

pub async fn get_codex_login(AuthSession(_): AuthSession) -> Json<Value> {
    Json(json!(codex_login::view()))
}

pub async fn post_codex_login(State(st): State<AppState>, AuthSession(_): AuthSession, Json(req): Json<StartReq>) -> Result<Json<Value>, AppError> {
    Ok(Json(json!(codex_login::start(&st, req.confirm).await?)))
}

pub async fn post_codex_cancel(AuthSession(_): AuthSession) -> Json<Value> {
    Json(json!(codex_login::cancel()))
}

#[derive(Deserialize)]
pub struct KeyReq {
    key: String,
    #[serde(default)]
    confirm: bool,
}

pub async fn get_keys(State(st): State<AppState>, AuthSession(_): AuthSession) -> Json<Value> {
    Json(api_key::view_keys(&st.config))
}

pub async fn post_claude_key(State(st): State<AppState>, AuthSession(_): AuthSession, Json(req): Json<KeyReq>) -> Result<Json<Value>, AppError> {
    api_key::set_claude(&st.config, &req.key).await?;
    Ok(Json(api_key::view_keys(&st.config)))
}

pub async fn delete_claude_key(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    api_key::clear_claude(&st.config).await?;
    Ok(Json(api_key::view_keys(&st.config)))
}

pub async fn post_codex_key(State(st): State<AppState>, AuthSession(_): AuthSession, Json(req): Json<KeyReq>) -> Result<Json<Value>, AppError> {
    api_key::set_codex(&st, &req.key, req.confirm).await?;
    Ok(Json(json!({ "ok": true })))
}
