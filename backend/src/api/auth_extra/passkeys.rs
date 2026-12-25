//! Quản lý Passkey khi đã đăng nhập: liệt kê, xóa, đăng ký thiết bị mới.

use crate::auth::middleware::AuthSession;
use crate::auth::webauthn::{check_client_data, decode_b64, is_valid_public_key, normalize_cred_id, request_host, rp_id};
use crate::auth::unix_now;
use crate::db::passkey_repo;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

const MAX_LABEL: usize = 60;

#[derive(Deserialize)]
pub struct RegisterReq {
    #[serde(default)]
    pub label: String,
    pub cred_id: String,
    pub public_key_spki_b64: String,
    pub client_data_json_b64: String,
}

/// Challenge đăng ký gắn với đúng phiên đã xin nó.
fn purpose(token_hash: &str) -> String {
    format!("passkey-create:{token_hash}")
}

pub async fn list(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    let items = st.db.run(passkey_repo::list).await?;
    Ok(Json(json!({ "items": items })))
}

pub async fn remove(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>) -> Result<StatusCode, AppError> {
    if st.db.run(move |conn| passkey_repo::delete(conn, &id)).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound("Không tìm thấy Passkey.".into()))
    }
}

pub async fn register_start(State(st): State<AppState>, AuthSession(sess): AuthSession, headers: HeaderMap) -> Result<Json<Value>, AppError> {
    let challenge = st.auth_flows.issue(&purpose(&sess.token_hash))?;
    Ok(Json(json!({ "challenge": challenge, "rp_id": rp_id(&request_host(&headers)), "rp_name": "Cascade" })))
}

pub async fn register_finish(
    State(st): State<AppState>,
    AuthSession(sess): AuthSession,
    headers: HeaderMap,
    Json(req): Json<RegisterReq>,
) -> Result<Json<Value>, AppError> {
    let bad = |m: &str| AppError::BadRequest(m.to_string());
    let client = decode_b64(&req.client_data_json_b64).ok_or_else(|| bad("clientDataJSON không hợp lệ."))?;
    let cred_id = normalize_cred_id(&req.cred_id).ok_or_else(|| bad("Mã Passkey không hợp lệ."))?;
    let spki = decode_b64(&req.public_key_spki_b64)
        .filter(|k| is_valid_public_key(k))
        .ok_or_else(|| bad("Chỉ hỗ trợ Passkey dùng khóa ES256 (P-256)."))?;
    check_client_data(&st.auth_flows, &client, "webauthn.create", &purpose(&sess.token_hash), &request_host(&headers)).map_err(bad)?;
    let label: String = match req.label.trim() {
        "" => "Passkey".into(),
        l => l.chars().take(MAX_LABEL).collect(),
    };
    let item = st.db.run(move |conn| passkey_repo::insert(conn, &cred_id, &label, &spki, unix_now())).await?;
    Ok(Json(json!({ "item": item })))
}
