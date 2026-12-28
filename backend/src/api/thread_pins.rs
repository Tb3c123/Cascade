//! Ghim hội thoại: đặt/bỏ ghim và nhập một lần ghim cũ từ `localStorage`.
use crate::auth::middleware::AuthSession;
use crate::auth::unix_now;
use crate::db::thread_repo::{self, ThreadRow};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::routing::{post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

const IMPORT_LIMIT: usize = 500;

#[derive(Deserialize)]
pub struct PinReq { pinned: bool }

#[derive(Deserialize)]
pub struct ImportReq { ids: Vec<String> }

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/threads/:id/pin", put(pin))
        .route("/api/threads/pins/import", post(import))
}

async fn pin(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
    Json(req): Json<PinReq>,
) -> Result<Json<ThreadRow>, AppError> {
    let row = st.db.run(move |conn| {
        thread_repo::set_pinned(conn, &id, req.pinned, unix_now())?;
        thread_repo::get_thread(conn, &id)?.ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))
    }).await?;
    Ok(Json(row))
}

async fn import(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Json(req): Json<ImportReq>,
) -> Result<Json<Value>, AppError> {
    if req.ids.len() > IMPORT_LIMIT {
        return Err(AppError::BadRequest(format!("Chỉ nhập tối đa {IMPORT_LIMIT} ghim một lần.")));
    }
    let total = req.ids.len();
    let imported = st.db.run(move |conn| {
        let now = unix_now();
        req.ids.iter().try_fold(0, |n, id| Ok(n + thread_repo::import_pin(conn, id, now)?))
    }).await?;
    Ok(Json(json!({ "imported": imported, "skipped": total - imported })))
}
