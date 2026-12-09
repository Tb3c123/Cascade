//! Session cookies, brute-force rate limiting, and Origin/CSRF validation.

use crate::auth::{random_hex, sha256_hex, unix_now};
use crate::db::{attempt_repo, auth_repo};
use crate::error::AppError;
use axum::http::{header, HeaderMap, Method};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use rusqlite::Connection;
use subtle::ConstantTimeEq;

pub const COOKIE_NAME: &str = "omnichat_session";
pub const TOTP_STAGE_TTL: i64 = 300;
pub const ACTIVE_STAGE_TTL: i64 = 7 * 24 * 3600;
const MAX_ATTEMPTS: i64 = 5;
const LOCK_SECS: i64 = 900;

pub struct IssuedSession {
    pub raw_token: String,
    pub raw_csrf: String,
}

pub fn derive_csrf(master_key: &[u8; 32], token_hash: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(master_key).expect("HMAC accepts any key length");
    mac.update(b"omnichat-csrf:");
    mac.update(token_hash.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

pub fn issue_session(conn: &Connection, master_key: &[u8; 32], stage: &str, ttl: i64) -> Result<IssuedSession, AppError> {
    let raw_token = random_hex::<32>()?;
    let token_hash = sha256_hex(&raw_token);
    let raw_csrf = derive_csrf(master_key, &token_hash);
    let now = unix_now();
    auth_repo::insert_session(
        conn,
        &token_hash,
        &sha256_hex(&raw_csrf),
        stage,
        now,
        now + ttl,
    )?;
    Ok(IssuedSession { raw_token, raw_csrf })
}

pub fn build_cookie(token: &str, max_age: i64, secure: bool) -> String {
    let sec = if secure { "; Secure" } else { "" };
    format!("{COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age}{sec}")
}

pub fn clear_cookie(secure: bool) -> String {
    build_cookie("", 0, secure)
}

pub fn extract_cookie(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let trimmed = part.trim();
        if let Some(val) = trimmed.strip_prefix(&format!("{COOKIE_NAME}=")) {
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

pub fn check_origin(headers: &HeaderMap) -> Result<(), AppError> {
    let Some(origin_hdr) = headers.get(header::ORIGIN) else {
        return Ok(());
    };
    let origin = origin_hdr
        .to_str()
        .map_err(|_| AppError::Forbidden("Header Origin không hợp lệ.".to_string()))?;
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let orig_host = origin
        .split("://")
        .nth(1)
        .unwrap_or("")
        .split('/')
        .next()
        .unwrap_or("");
    if !host.is_empty() && !orig_host.eq_ignore_ascii_case(host) {
        return Err(AppError::Forbidden("Origin không khớp với máy chủ.".to_string()));
    }
    Ok(())
}

pub fn verify_csrf(headers: &HeaderMap, expected_csrf_hash: &str) -> Result<(), AppError> {
    let provided = headers
        .get("x-csrf-token")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::Forbidden("Thiếu X-CSRF-Token.".to_string()))?;
    let provided_hash = sha256_hex(provided);
    if !bool::from(provided_hash.as_bytes().ct_eq(expected_csrf_hash.as_bytes())) {
        return Err(AppError::Forbidden("X-CSRF-Token không hợp lệ.".to_string()));
    }
    Ok(())
}

pub fn is_mutating(method: &Method) -> bool {
    !matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
}

pub fn check_attempt_lock(conn: &Connection, scope: &str) -> Result<(), AppError> {
    let now = unix_now();
    if let Some(row) = attempt_repo::get_attempt(conn, scope)? {
        if let Some(until) = row.locked_until {
            if until > now {
                let retry_after = (until - now) as u64;
                return Err(AppError::TooManyRequests {
                    retry_after,
                    message: format!("Quá số lần thử sai. Vui lòng thử lại sau {retry_after} giây."),
                });
            }
        }
    }
    Ok(())
}

pub fn record_failed_attempt(conn: &Connection, scope: &str) -> Result<Option<u64>, AppError> {
    let now = unix_now();
    let row = attempt_repo::get_attempt(conn, scope)?;
    let (failures, window_start) = match row {
        Some(r) if now - r.window_started_at <= LOCK_SECS => (r.failures + 1, r.window_started_at),
        _ => (1, now),
    };
    let locked_until = if failures >= MAX_ATTEMPTS {
        Some(now + LOCK_SECS)
    } else {
        None
    };
    attempt_repo::upsert_attempt(conn, scope, failures, window_start, locked_until)?;
    Ok(locked_until.map(|u| (u - now).max(1) as u64))
}
#[test]
fn csrf_is_stable_and_bound_to_key_and_session() {
    let token = derive_csrf(&[1; 32], "session");
    assert_eq!(token, derive_csrf(&[1; 32], "session"));
    assert_ne!(token, derive_csrf(&[2; 32], "session"));
    assert_ne!(token, derive_csrf(&[1; 32], "another"));
}
