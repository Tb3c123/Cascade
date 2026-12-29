//! `/internal/history/*` cho MCP `search_chat_history` và `read_chat_history`.
use super::{open_ro, read, search};
use crate::error::AppError;
use crate::state::AppState;
use axum::{extract::State, http::HeaderMap, routing::post, Json, Router};
use rusqlite::Connection;
use serde_json::Value;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/internal/history/search", post(search_history))
        .route("/internal/history/read", post(read_history))
}

async fn search_history(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<search::SearchReq>) -> Result<Json<Value>, AppError> {
    query(&st, &headers, move |conn| search::search(conn, &req)).await
}

async fn read_history(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<read::ReadReq>) -> Result<Json<Value>, AppError> {
    query(&st, &headers, move |conn| read::read(conn, &req)).await
}

async fn query(
    st: &AppState, headers: &HeaderMap, f: impl FnOnce(&Connection) -> Result<Value, AppError> + Send + 'static,
) -> Result<Json<Value>, AppError> {
    let token = headers.get("x-internal-token").and_then(|v| v.to_str().ok()).unwrap_or("");
    if token != st.internal_token { return Err(AppError::Unauthorized("Invalid internal token".into())); }
    let path = st.config.db_path.clone();
    tokio::task::spawn_blocking(move || f(&open_ro(&path)?)).await
        .map_err(|e| AppError::Internal(format!("history task: {e}")))?.map(Json)
}
