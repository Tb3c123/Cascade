//! Auth HTTP endpoints: initial setup, password login, TOTP 2FA verify, logout.

use crate::auth::middleware::{AuthSession, ChallengeSession};
use crate::auth::password::{hash_password, verify_password};
use crate::auth::session::{
    build_cookie, check_attempt_lock, check_origin, clear_cookie, issue_session, record_failed_attempt,
    IssuedSession, ACTIVE_STAGE_TTL, TOTP_STAGE_TTL,
};
use crate::auth::totp::{decrypt_secret, encrypt_secret, otpauth_uri, verify_totp_code};
use crate::auth::{random_bytes, unix_now};
use crate::db::{attempt_repo, auth_repo};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
pub struct PasswordReq { pub password: String }

#[derive(Deserialize)]
pub struct TotpReq { pub code: String }

pub(crate) fn with_cookie(status: StatusCode, cookie: String, body: serde_json::Value) -> Response {
    let mut resp = (status, Json(body)).into_response();
    if let Ok(val) = HeaderValue::from_str(&cookie) {
        resp.headers_mut().insert(header::SET_COOKIE, val);
    }
    resp
}

/// Phản hồi chung khi vừa cấp phiên `active`.
pub(crate) fn active_response(issued: &IssuedSession, secure: bool) -> Response {
    let cookie = build_cookie(&issued.raw_token, ACTIVE_STAGE_TTL, secure);
    with_cookie(StatusCode::OK, cookie, json!({ "stage": "active", "csrf_token": issued.raw_csrf }))
}

/// Ghi một lần thử sai: 401 kèm lý do, hoặc 429 khi vừa chạm ngưỡng khóa.
pub(crate) fn reject_attempt(conn: &Connection, scope: &str, why: &str) -> AppError {
    match record_failed_attempt(conn, scope) {
        Ok(Some(retry_after)) => AppError::TooManyRequests {
            retry_after,
            message: format!("Thử sai quá 5 lần. Khóa {retry_after}s."),
        },
        Ok(None) => AppError::Unauthorized(why.to_string()),
        Err(e) => e,
    }
}

pub async fn setup(
    State(st): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PasswordReq>,
) -> Result<Response, AppError> {
    check_origin(&headers)?;
    let pw_hash = hash_password(&req.password)?;
    let secret = random_bytes::<20>()?;
    let uri = otpauth_uri("Cascade", "po@cascade.local", &secret);
    let enc = encrypt_secret(&st.config.master_key, &secret)?;
    let secure = st.config.cookie_secure;
    let issued = st.db.run(move |conn| {
        auth_repo::insert_auth_config(conn, &pw_hash, &enc, unix_now())?;
        issue_session(conn, &st.config.master_key, "totp", TOTP_STAGE_TTL)
    }).await?;
    let cookie = build_cookie(&issued.raw_token, TOTP_STAGE_TTL, secure);
    Ok(with_cookie(
        StatusCode::CREATED,
        cookie,
        json!({ "stage": "totp", "otpauth_uri": uri, "csrf_token": issued.raw_csrf }),
    ))
}

pub async fn login(
    State(st): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PasswordReq>,
) -> Result<Response, AppError> {
    check_origin(&headers)?;
    let pw = req.password;
    let secure = st.config.cookie_secure;
    let (issued, totp_off) = st.db.run(move |conn| {
        check_attempt_lock(conn, "login")?;
        let cfg = auth_repo::get_auth_config(conn)?
            .ok_or_else(|| AppError::Conflict("Chưa thiết lập mật khẩu ban đầu.".into()))?;
        if !verify_password(&pw, &cfg.password_hash) {
            return Err(reject_attempt(conn, "login", "Mật khẩu không đúng."));
        }
        attempt_repo::clear_attempt(conn, "login")?;
        // Từng bật TOTP rồi bị tắt nghĩa là đã khôi phục: mật khẩu mới là đủ. Chưa từng bật thì vẫn phải bật.
        let totp_off = !cfg.totp_enabled && cfg.last_totp_step.is_some();
        let (stage, ttl) = if totp_off { ("active", ACTIVE_STAGE_TTL) } else { ("totp", TOTP_STAGE_TTL) };
        issue_session(conn, &st.config.master_key, stage, ttl).map(|s| (s, totp_off))
    }).await?;
    if totp_off {
        return Ok(active_response(&issued, secure));
    }
    let cookie = build_cookie(&issued.raw_token, TOTP_STAGE_TTL, secure);
    Ok(with_cookie(StatusCode::OK, cookie, json!({ "stage": "totp", "csrf_token": issued.raw_csrf })))
}

pub async fn verify_totp(
    State(st): State<AppState>,
    ChallengeSession(chal): ChallengeSession,
    Json(req): Json<TotpReq>,
) -> Result<Response, AppError> {
    let key = st.config.master_key;
    let secure = st.config.cookie_secure;
    let code = req.code;
    let now = unix_now().max(0) as u64;
    let issued = st.db.run(move |conn| {
        check_attempt_lock(conn, "totp")?;
        let cfg = auth_repo::get_auth_config(conn)?
            .ok_or_else(|| AppError::Unauthorized("Chưa có cấu hình TOTP.".into()))?;
        let secret = decrypt_secret(&key, &cfg.totp_secret_enc)?;
        let Some(step) = verify_totp_code(&secret, &code, now, cfg.last_totp_step)? else {
            return Err(reject_attempt(conn, "totp", "Mã TOTP không hợp lệ hoặc đã sử dụng."));
        };
        attempt_repo::clear_attempt(conn, "totp")?;
        auth_repo::update_totp_step(conn, step, true)?;
        auth_repo::delete_session(conn, &chal.token_hash)?;
        issue_session(conn, &key, "active", ACTIVE_STAGE_TTL)
    }).await?;
    Ok(active_response(&issued, secure))
}

pub async fn logout(State(st): State<AppState>, AuthSession(sess): AuthSession) -> Result<Response, AppError> {
    st.db.run(move |conn| auth_repo::delete_session(conn, &sess.token_hash)).await?;
    Ok(with_cookie(StatusCode::NO_CONTENT, clear_cookie(st.config.cookie_secure), json!(null)))
}

pub async fn logout_all(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Response, AppError> {
    st.db.run(auth_repo::delete_all_sessions).await?;
    Ok(with_cookie(StatusCode::NO_CONTENT, clear_cookie(st.config.cookie_secure), json!(null)))
}
