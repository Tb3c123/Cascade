//! Đăng nhập bằng Passkey: vào thẳng phiên `active`, không hỏi thêm TOTP.

use crate::api::auth_routes::{active_response, reject_attempt};
use crate::auth::flows::AuthFlows;
use crate::auth::session::{check_attempt_lock, check_origin, issue_session, ACTIVE_STAGE_TTL};
use crate::auth::unix_now;
use crate::auth::webauthn::{check_client_data, counter_ok, decode_b64, normalize_cred_id, request_host, rp_id, verify_assertion};
use crate::db::{attempt_repo, passkey_repo};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::Json;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{json, Value};

const SCOPE: &str = "passkey";
const PURPOSE: &str = "passkey-get";

#[derive(Deserialize)]
pub struct LoginReq {
    pub cred_id: String,
    pub authenticator_data_b64: String,
    pub client_data_json_b64: String,
    pub signature_b64: String,
}

pub async fn start(State(st): State<AppState>, headers: HeaderMap) -> Result<Json<Value>, AppError> {
    check_origin(&headers)?;
    let ids: Vec<String> = st.db.run(passkey_repo::list).await?.into_iter().map(|p| p.cred_id).collect();
    Ok(Json(json!({ "challenge": st.auth_flows.issue(PURPOSE)?, "allow_credentials": ids })))
}

/// `Ok(Err(lý do))` là từ chối (tính vào số lần thử sai); `Err` ngoài là lỗi hệ thống.
fn verify(conn: &Connection, flows: &AuthFlows, req: &LoginReq, host: &str) -> Result<Result<(String, u32), &'static str>, AppError> {
    let parts = (
        normalize_cred_id(&req.cred_id),
        decode_b64(&req.authenticator_data_b64),
        decode_b64(&req.client_data_json_b64),
        decode_b64(&req.signature_b64),
    );
    let (Some(cred_id), Some(auth), Some(client), Some(sig)) = parts else {
        return Ok(Err("Dữ liệu Passkey không hợp lệ."));
    };
    let Some(key) = passkey_repo::get_key(conn, &cred_id)? else {
        return Ok(Err("Passkey này chưa được đăng ký."));
    };
    Ok(check_client_data(flows, &client, "webauthn.get", PURPOSE, host)
        .and_then(|()| verify_assertion(&key.public_key_spki, &auth, &client, &sig, rp_id(host)))
        .and_then(|n| if counter_ok(key.sign_count, n) { Ok((cred_id, n)) } else { Err("Bộ đếm Passkey bị lùi, có thể khóa đã bị sao chép.") }))
}

pub async fn finish(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<LoginReq>) -> Result<Response, AppError> {
    check_origin(&headers)?;
    let host = request_host(&headers);
    let key = st.config.master_key;
    let flows = st.auth_flows.clone();
    let issued = st.db.run(move |conn| {
        check_attempt_lock(conn, SCOPE)?;
        let (cred_id, count) = match verify(conn, &flows, &req, &host)? {
            Ok(v) => v,
            Err(why) => return Err(reject_attempt(conn, SCOPE, why)),
        };
        attempt_repo::clear_attempt(conn, SCOPE)?;
        passkey_repo::mark_used(conn, &cred_id, i64::from(count), unix_now())?;
        issue_session(conn, &key, "active", ACTIVE_STAGE_TTL)
    }).await?;
    Ok(active_response(&issued, st.config.cookie_secure))
}
