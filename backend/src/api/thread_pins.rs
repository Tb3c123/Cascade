//! Ghim hội thoại (đặt/bỏ, nhập một lần ghim cũ từ `localStorage`) và cất kho.
use crate::auth::middleware::AuthSession;
use crate::auth::unix_now;
use crate::db::cli_session_repo::has_active_run;
use crate::db::thread_repo::{self, ThreadRow};
use crate::error::AppError;
use crate::state::AppState;
use crate::worktree::state as wt_state;
use axum::extract::{Path, State};
use axum::routing::{post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

const IMPORT_LIMIT: usize = 500;

#[derive(Deserialize)]
pub struct PinReq { pinned: bool }

#[derive(Deserialize)]
pub struct ArchiveReq { archived: bool }

#[derive(Deserialize)]
pub struct ImportReq { ids: Vec<String> }

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/threads/:id/pin", put(pin))
        .route("/api/threads/pins/import", post(import))
        .route("/api/threads/:id/archive", put(archive))
}

async fn archive(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
    Json(req): Json<ArchiveReq>,
) -> Result<Json<Value>, AppError> {
    let tid = id.clone();
    // Kiểm tra và ghi trong cùng một lần giữ kết nối để lượt chạy không chen vào giữa.
    let archived_at = st.db.run(move |conn| {
        let t = thread_repo::get_thread(conn, &tid)?.ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
        if req.archived {
            if !matches!(t.kind.as_str(), "personal" | "schedule") {
                return Err(AppError::BadRequest("Chỉ cất được chat cá nhân hoặc chat lịch chạy.".into()));
            }
            if has_active_run(conn, &tid)? {
                return Err(AppError::Conflict("Thread đang chạy, hãy Stop trước khi cất.".into()));
            }
            if wt_state::status(conn, &tid)?.is_some_and(|w| w.state == "preparing") {
                return Err(AppError::Conflict("Nhánh riêng đang được chuẩn bị, đợi xong rồi cất.".into()));
            }
        }
        let at = req.archived.then(|| t.archived_at.unwrap_or_else(unix_now));
        thread_repo::set_archived(conn, &tid, at)?;
        Ok(at)
    }).await?;
    Ok(Json(json!({ "id": id, "archived_at": archived_at })))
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
