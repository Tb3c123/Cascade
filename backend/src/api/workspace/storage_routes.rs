//! Kiểm kê và xoá hội thoại gốc.

use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::{delete, inventory, lifecycle, lifecycle_worker, preview};
use axum::extract::{Query, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct DeleteReq {
    items: Vec<delete::Target>,
    #[serde(default)]
    unlock: Vec<String>,
    /// Thiếu trường này thì chỉ xem trước.
    #[serde(default = "preview")]
    dry_run: bool,
}

fn preview() -> bool { true }

pub async fn get_inventory(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    Ok(Json(json!({ "items": inventory::collect(&st.db, &st.config).await? })))
}

/// Xem trước vòng đời phiên; `dry_run` cho biết worker nền có đang xóa thật hay không.
pub async fn get_lifecycle(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    let (summary, items) = lifecycle::report(&st.db, &st.config).await?;
    Ok(Json(json!({ "dry_run": lifecycle_worker::dry_run(), "summary": summary, "items": items })))
}

pub async fn delete_conversations(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Json(req): Json<DeleteReq>,
) -> Result<Json<Value>, AppError> {
    let results = delete::delete(&st.db, &st.config, &req.items, &req.unlock, req.dry_run).await?;
    Ok(Json(json!({ "dry_run": req.dry_run, "results": results })))
}

#[derive(Deserialize)]
pub struct PreviewReq { cli: String, native_id: String }

/// Đường dẫn lấy từ kiểm kê, không nhận từ client.
pub async fn preview_conversation(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Query(req): Query<PreviewReq>,
) -> Result<Json<preview::Preview>, AppError> {
    let items = inventory::collect(&st.db, &st.config).await?;
    let found = items.iter().find(|c| c.cli == req.cli && c.native_id == req.native_id)
        .ok_or_else(|| AppError::NotFound("Không tìm thấy phiên.".into()))?;
    Ok(Json(preview::read(&st.config, found)))
}
