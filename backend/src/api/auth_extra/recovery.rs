//! Sinh 8 mã khôi phục và đặt lại mật khẩu bằng một mã chưa dùng.

use crate::api::auth_routes::{active_response, reject_attempt};
use crate::auth::middleware::AuthSession;
use crate::auth::password::{hash_unchecked, validate_password_len, MIN_RECOVERY_PASSWORD_LEN};
use crate::auth::recovery::{generate_code, hash_code, CODE_COUNT};
use crate::auth::session::{check_attempt_lock, check_origin, issue_session, ACTIVE_STAGE_TTL};
use crate::auth::{random_hex, unix_now};
use crate::db::{attempt_repo, recovery_repo};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

const SCOPE: &str = "recovery";

#[derive(Deserialize)]
pub struct ResetReq {
    pub code: String,
    pub new_password: String,
}

/// Mã gốc chỉ xuất hiện đúng một lần ở phản hồi này; DB chỉ giữ SHA-256.
pub async fn regenerate(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    let codes = (0..CODE_COUNT).map(|_| generate_code()).collect::<Result<Vec<_>, _>>()?;
    let rows = codes.iter().map(|c| Ok((random_hex::<8>()?, hash_code(c)))).collect::<Result<Vec<_>, AppError>>()?;
    st.db.run(move |conn| recovery_repo::replace_codes(conn, &rows, unix_now())).await?;
    Ok(Json(json!({ "codes": codes })))
}

pub async fn reset(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<ResetReq>) -> Result<Response, AppError> {
    check_origin(&headers)?;
    validate_password_len(&req.new_password, MIN_RECOVERY_PASSWORD_LEN)?;
    let key = st.config.master_key;
    let issued = st.db.run(move |conn| {
        check_attempt_lock(conn, SCOPE)?;
        let code_hash = hash_code(&req.code);
        if !recovery_repo::is_unused(conn, &code_hash)? {
            return Err(reject_attempt(conn, SCOPE, "Mã khôi phục không đúng hoặc đã dùng."));
        }
        // Chỉ chạy Argon2 khi mã đúng, để người lạ không ép máy chủ tính toán nặng.
        let pw_hash = hash_unchecked(&req.new_password)?;
        recovery_repo::consume_and_reset(conn, &code_hash, &pw_hash, unix_now())?;
        // Chủ máy vừa chứng minh danh tính: bỏ luôn khóa thử sai ở ô mật khẩu.
        attempt_repo::clear_attempt(conn, SCOPE)?;
        attempt_repo::clear_attempt(conn, "login")?;
        issue_session(conn, &key, "active", ACTIVE_STAGE_TTL)
    }).await?;
    Ok(active_response(&issued, st.config.cookie_secure))
}
