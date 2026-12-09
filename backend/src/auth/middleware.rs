//! Axum request extractors enforcing session stage, Origin, and CSRF token.

use crate::auth::session::{check_origin, extract_cookie, is_mutating, verify_csrf};
use crate::auth::{sha256_hex, unix_now};
use crate::db::auth_repo::{self, SessionRow};
use crate::error::AppError;
use crate::state::AppState;
use axum::async_trait;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;

#[derive(Clone, Debug)]
pub struct AuthSession(pub SessionRow);

#[derive(Clone, Debug)]
pub struct ChallengeSession(pub SessionRow);

async fn load_session(parts: &Parts, state: &AppState) -> Result<SessionRow, AppError> {
    if is_mutating(&parts.method) {
        check_origin(&parts.headers)?;
    }
    let raw = extract_cookie(&parts.headers)
        .ok_or_else(|| AppError::Unauthorized("Chưa đăng nhập.".to_string()))?;
    let hash = sha256_hex(&raw);
    let row = state
        .db
        .run(move |conn| auth_repo::get_session(conn, &hash))
        .await?
        .ok_or_else(|| AppError::Unauthorized("Phiên đăng nhập không hợp lệ.".to_string()))?;
    if row.expires_at <= unix_now() {
        let expired_hash = row.token_hash.clone();
        let _ = state
            .db
            .run(move |conn| auth_repo::delete_session(conn, &expired_hash))
            .await;
        return Err(AppError::Unauthorized("Phiên đăng nhập đã hết hạn.".to_string()));
    }
    if is_mutating(&parts.method) {
        verify_csrf(&parts.headers, &row.csrf_hash)?;
    }
    Ok(row)
}

#[async_trait]
impl FromRequestParts<AppState> for AuthSession {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let row = load_session(parts, state).await?;
        if row.stage != "active" {
            return Err(AppError::Unauthorized("Cần hoàn tất xác thực 2 lớp (TOTP).".to_string()));
        }
        Ok(Self(row))
    }
}

#[async_trait]
impl FromRequestParts<AppState> for ChallengeSession {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let row = load_session(parts, state).await?;
        Ok(Self(row))
    }
}
