//! Auth HTTP endpoints: me, initial setup, password login, TOTP 2FA verify, logout.

use crate::auth::middleware::{AuthSession, ChallengeSession};
use crate::auth::password::{hash_password, verify_password};
use crate::auth::session::{
    build_cookie, check_attempt_lock, check_origin, clear_cookie, extract_cookie, issue_session,
    derive_csrf, record_failed_attempt, ACTIVE_STAGE_TTL, TOTP_STAGE_TTL,
};
use crate::auth::totp::{decrypt_secret, encrypt_secret, otpauth_uri, verify_totp_code};
use crate::auth::{random_bytes, sha256_hex, unix_now};
use crate::db::{attempt_repo, auth_repo};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
pub struct PasswordReq { pub password: String }

#[derive(Deserialize)]
pub struct TotpReq { pub code: String }

fn with_cookie(status: StatusCode, cookie: String, body: serde_json::Value) -> Response {
    let mut resp = (status, Json(body)).into_response();
    if let Ok(val) = HeaderValue::from_str(&cookie) {
        resp.headers_mut().insert(header::SET_COOKIE, val);
    }
    resp
}

pub async fn me(State(st): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    let raw = extract_cookie(&headers);
    let now = unix_now();
    let (configured, sess) = st.db.run(move |conn| {
        let cfg = auth_repo::get_auth_config(conn)?;
        let row = match raw {
            Some(tok) => auth_repo::get_session(conn, &sha256_hex(&tok))?,
            None => None,
        };
        Ok((cfg.is_some(), row))
    }).await?;
    let active = sess.filter(|s| s.expires_at > now);
    if crate::config::is_local_desktop() && active.as_ref().is_none_or(|s| s.stage != "active") {
        let issued = st.db.run(move |conn| issue_session(conn, &st.config.master_key, "active", ACTIVE_STAGE_TTL)).await?;
        let cookie = build_cookie(&issued.raw_token, ACTIVE_STAGE_TTL, false);
        return Ok(with_cookie(StatusCode::OK, cookie, json!({ "setup_required": false, "stage": "active", "csrf_token": issued.raw_csrf })));
    }
    let (stage, csrf) = active.map(|s| {
        (Some(s.stage), Some(derive_csrf(&st.config.master_key, &s.token_hash)))
    }).unwrap_or((None, None));
    Ok((StatusCode::OK, Json(json!({ "setup_required": !configured, "stage": stage, "csrf_token": csrf }))).into_response())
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
    let issued = st.db.run(move |conn| {
        check_attempt_lock(conn, "login")?;
        let cfg = auth_repo::get_auth_config(conn)?
            .ok_or_else(|| AppError::Conflict("Chưa thiết lập mật khẩu ban đầu.".into()))?;
        if !verify_password(&pw, &cfg.password_hash) {
            if let Some(retry_after) = record_failed_attempt(conn, "login")? {
                return Err(AppError::TooManyRequests {
                    retry_after,
                    message: format!("Sai mật khẩu quá 5 lần. Khóa {retry_after}s."),
                });
            }
            return Err(AppError::Unauthorized("Mật khẩu không đúng.".into()));
        }
        attempt_repo::clear_attempt(conn, "login")?;
        issue_session(conn, &st.config.master_key, "totp", TOTP_STAGE_TTL)
    }).await?;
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
            if let Some(retry_after) = record_failed_attempt(conn, "totp")? {
                return Err(AppError::TooManyRequests {
                    retry_after,
                    message: format!("Sai mã TOTP quá 5 lần. Khóa {retry_after}s."),
                });
            }
            return Err(AppError::Unauthorized("Mã TOTP không hợp lệ hoặc đã sử dụng.".into()));
        };
        attempt_repo::clear_attempt(conn, "totp")?;
        auth_repo::update_totp_step(conn, step, true)?;
        auth_repo::delete_session(conn, &chal.token_hash)?;
        issue_session(conn, &key, "active", ACTIVE_STAGE_TTL)
    }).await?;
    let cookie = build_cookie(&issued.raw_token, ACTIVE_STAGE_TTL, secure);
    Ok(with_cookie(StatusCode::OK, cookie, json!({ "stage": "active", "csrf_token": issued.raw_csrf })))
}

pub async fn logout(State(st): State<AppState>, AuthSession(sess): AuthSession) -> Result<Response, AppError> {
    st.db.run(move |conn| auth_repo::delete_session(conn, &sess.token_hash)).await?;
    Ok(with_cookie(StatusCode::NO_CONTENT, clear_cookie(st.config.cookie_secure), json!(null)))
}

pub async fn logout_all(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Response, AppError> {
    st.db.run(auth_repo::delete_all_sessions).await?;
    Ok(with_cookie(StatusCode::NO_CONTENT, clear_cookie(st.config.cookie_secure), json!(null)))
}
