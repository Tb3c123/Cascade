//! `GET /api/auth/me`: trạng thái phiên và các cách đăng nhập đang có.

use crate::api::auth_routes::with_cookie;
use crate::auth::session::{build_cookie, derive_csrf, extract_cookie, issue_session, ACTIVE_STAGE_TTL};
use crate::auth::{sha256_hex, unix_now};
use crate::db::{auth_repo, linked_repo, passkey_repo, recovery_repo};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use rusqlite::Connection;
use serde_json::{json, Value};

/// Công khai vì màn hình đăng nhập cần biết nên hiện nút nào; không chứa định danh hay khóa.
fn sign_in_options(conn: &Connection) -> Result<Value, AppError> {
    let linked: Vec<String> = linked_repo::list_linked(conn)?.into_iter().map(|a| a.provider).collect();
    let github = linked_repo::get_config(conn, "github")?.is_some();
    let google = linked_repo::get_config(conn, "google")?.is_some_and(|c| c.client_secret_enc.is_some());
    Ok(json!({
        "passkey_count": passkey_repo::count(conn)?,
        "recovery_codes_left": recovery_repo::count_unused(conn)?,
        "linked_providers": linked,
        "oauth_configured": { "github": github, "google": google },
    }))
}

pub async fn me(State(st): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    let raw = extract_cookie(&headers);
    let now = unix_now();
    let (configured, sess, mut body) = st.db.run(move |conn| {
        let cfg = auth_repo::get_auth_config(conn)?;
        let row = match raw {
            Some(tok) => auth_repo::get_session(conn, &sha256_hex(&tok))?,
            None => None,
        };
        Ok((cfg.is_some(), row, sign_in_options(conn)?))
    }).await?;
    let active = sess.filter(|s| s.expires_at > now);
    if crate::config::is_local_desktop() && active.as_ref().is_none_or(|s| s.stage != "active") {
        let issued = st.db.run(move |conn| issue_session(conn, &st.config.master_key, "active", ACTIVE_STAGE_TTL)).await?;
        body["setup_required"] = json!(false);
        body["stage"] = json!("active");
        body["csrf_token"] = json!(issued.raw_csrf);
        return Ok(with_cookie(StatusCode::OK, build_cookie(&issued.raw_token, ACTIVE_STAGE_TTL, false), body));
    }
    body["setup_required"] = json!(!configured);
    body["csrf_token"] = json!(active.as_ref().map(|s| derive_csrf(&st.config.master_key, &s.token_hash)));
    body["stage"] = json!(active.map(|s| s.stage));
    Ok((StatusCode::OK, Json(body)).into_response())
}
