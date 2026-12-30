//! Xác thực `x-internal-token` dùng chung cho mọi route `/internal/*` (MCP tool).
use crate::error::AppError;
use crate::state::AppState;
use axum::http::HeaderMap;

pub(crate) fn check(st: &AppState, headers: &HeaderMap) -> Result<(), AppError> {
    let tok = headers.get("x-internal-token").and_then(|v| v.to_str().ok()).unwrap_or("");
    if tok != st.internal_token {
        return Err(AppError::Unauthorized("Invalid internal token".into()));
    }
    Ok(())
}
