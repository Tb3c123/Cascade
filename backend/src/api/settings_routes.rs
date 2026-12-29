//! Orchestrator customization settings endpoints (GET / PUT) và ngưỡng tự làm mới phiên (PATCH).

use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::orchestrator::settings::{load_settings, save_settings, OrchestratorSettings};
use crate::state::AppState;
use axum::extract::State;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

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

#[derive(Deserialize)]
pub struct ThresholdReq {
    pub cli: String,
    /// 0 = tự động.
    pub tokens: u64,
}

/// Chỉ đổi ngưỡng của một CLI. Đọc, sửa, ghi trong cùng một lần giữ DB nên không đè cài đặt khác đang lưu.
pub async fn patch_context_threshold(
    State(st): State<AppState>, AuthSession(_): AuthSession, Json(req): Json<ThresholdReq>,
) -> Result<Json<Value>, AppError> {
    let saved = st.db.run(move |conn| {
        let mut cfg = load_settings(conn)?;
        let rotate = &mut cfg.context_guard.rotate_tokens;
        if !rotate.set(&req.cli, req.tokens) { return Err(AppError::BadRequest(format!("CLI không hợp lệ: {}", req.cli))); }
        if !rotate.is_valid() {
            return Err(AppError::BadRequest("Ngưỡng làm mới phải là 0 (tự động) hoặc từ 100.000 đến 1.000.000 token.".into()));
        }
        save_settings(conn, &cfg)?;
        Ok(cfg.context_guard.rotate_tokens)
    }).await?;
    Ok(Json(json!({ "ok": true, "rotate_tokens": saved })))
}
