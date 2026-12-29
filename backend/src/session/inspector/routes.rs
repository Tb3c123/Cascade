//! `GET /api/threads/:id/context-detail` và `POST .../measure`.

use super::{detail, measure, ContextCliDetail};
use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

/// Đủ cả 3 CLI, CLI đang dùng đứng đầu. Không chạy CLI nào.
pub async fn get_detail(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>) -> Result<Json<Value>, AppError> {
    let (active, clis) = detail::all(&st, &id).await?;
    Ok(Json(json!({ "thread_id": id, "active_cli": active, "clis": clis })))
}

#[derive(Deserialize)]
pub struct MeasureReq {
    pub cli: String,
    /// Đo lại dù số cũ còn hạn.
    #[serde(default)]
    pub force: bool,
}

/// Trả một mục `clis` như của `get_detail`. Đo hỏng vẫn là 200: `breakdown` trống và lý do nằm ở `note`.
pub async fn post_measure(
    State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>, Json(req): Json<MeasureReq>,
) -> Result<Json<ContextCliDetail>, AppError> {
    if req.cli != "claude" { return Err(AppError::BadRequest("Chỉ claude đo được bằng /context.".into())); }
    // Tách khỏi request: đóng bảng giữa chừng thì lượt đo vẫn chạy hết và lưu lại.
    tokio::spawn(measure::run(st, id, req.force)).await.map_err(|e| AppError::Internal(format!("đo ngữ cảnh: {e}")))?.map(Json)
}
