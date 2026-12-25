//! Trang Bảo mật: tổng quan, cấu hình OAuth tự nhập và gỡ liên kết.

use crate::auth::middleware::AuthSession;
use crate::auth::totp::encrypt_secret;
use crate::auth::unix_now;
use crate::db::{linked_repo, passkey_repo, recovery_repo};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

const MAX_FIELD: usize = 512;

#[derive(Deserialize)]
pub struct ConfigReq {
    pub provider: String,
    pub client_id: String,
    pub client_secret: Option<String>,
}

fn check_provider(provider: &str) -> Result<(), AppError> {
    if matches!(provider, "github" | "google") {
        return Ok(());
    }
    Err(AppError::BadRequest("Chỉ hỗ trợ github hoặc google.".into()))
}

/// Không bao giờ trả secret, chỉ báo đã có hay chưa.
pub async fn overview(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    st.db.run(|conn| {
        let github = linked_repo::get_config(conn, "github")?;
        let google = linked_repo::get_config(conn, "google")?;
        Ok(Json(json!({
            "passkeys": passkey_repo::list(conn)?,
            "recovery_codes_left": recovery_repo::count_unused(conn)?,
            "linked": linked_repo::list_linked(conn)?,
            "oauth": {
                "github_client_id": github.map(|c| c.client_id),
                "google_has_secret": google.as_ref().is_some_and(|c| c.client_secret_enc.is_some()),
                "google_client_id": google.map(|c| c.client_id),
            },
        })))
    }).await
}

pub async fn put_config(State(st): State<AppState>, AuthSession(_): AuthSession, Json(req): Json<ConfigReq>) -> Result<Json<Value>, AppError> {
    check_provider(&req.provider)?;
    let client_id = req.client_id.trim().to_string();
    let secret = req.client_secret.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if client_id.is_empty() || client_id.len() > MAX_FIELD || secret.as_ref().is_some_and(|s| s.len() > MAX_FIELD) {
        return Err(AppError::BadRequest("Client ID hoặc Client Secret không hợp lệ.".into()));
    }
    let enc = secret.map(|s| encrypt_secret(&st.config.master_key, s.as_bytes())).transpose()?;
    st.db.run(move |conn| linked_repo::put_config(conn, &req.provider, &client_id, enc.as_deref(), unix_now())).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn unlink(State(st): State<AppState>, AuthSession(_): AuthSession, Path(provider): Path<String>) -> Result<StatusCode, AppError> {
    check_provider(&provider)?;
    if st.db.run(move |conn| linked_repo::delete_linked(conn, &provider)).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound("Chưa liên kết tài khoản này.".into()))
    }
}
