//! Google OAuth 2.0 (authorization code): trình duyệt đi thẳng qua hai địa chỉ GET này.
//! Callback luôn chuyển về `/?auth=...` hoặc `/?auth_error=...` để giao diện hiện thông báo.

use super::identity::{account, ensure_recoverable, link, recover, Mode};
use crate::auth::middleware::AuthSession;
use crate::auth::oauth_http::{get_json, post_form, url_encode};
use crate::auth::session::{build_cookie, ACTIVE_STAGE_TTL};
use crate::auth::totp::decrypt_secret;
use crate::auth::webauthn::request_host;
use crate::auth::{random_hex, sha256_hex};
use crate::db::linked_repo::{self, LinkedAccount};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use serde_json::json;

const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const USER_URL: &str = "https://openidconnect.googleapis.com/v1/userinfo";
const NONCE_COOKIE: &str = "cascade_oauth";

#[derive(Deserialize)]
pub struct StartQuery { pub mode: Mode }

#[derive(Deserialize)]
pub struct CallbackQuery { pub code: Option<String>, pub state: Option<String> }

fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|v| v.to_str().ok())
}

/// Phải khớp từng ký tự với Authorized redirect URI khai báo trên Google Cloud.
fn redirect_uri(headers: &HeaderMap, secure: bool) -> String {
    let fwd = header_str(headers, "x-forwarded-proto").and_then(|v| v.split(',').next()).map(str::trim);
    let scheme = if secure || fwd == Some("https") { "https" } else { "http" };
    format!("{scheme}://{}/api/auth/google/callback", request_host(headers))
}

/// GET không có CSRF token: chặn trang lạ ép trình duyệt đang đăng nhập liên kết tài khoản của kẻ khác.
fn started_here(headers: &HeaderMap) -> bool {
    if let Some(site) = header_str(headers, "sec-fetch-site") {
        return matches!(site, "same-origin" | "none");
    }
    let from = header_str(headers, "referer").and_then(|r| r.split("://").nth(1)).and_then(|r| r.split('/').next());
    from.is_some_and(|h| h.eq_ignore_ascii_case(&request_host(headers)))
}

fn nonce_cookie(value: &str, max_age: i64, secure: bool) -> String {
    let sec = if secure { "; Secure" } else { "" };
    format!("{NONCE_COOKIE}={value}; HttpOnly; SameSite=Lax; Path=/api/auth/google; Max-Age={max_age}{sec}")
}

fn read_nonce(headers: &HeaderMap) -> Option<String> {
    let raw = header_str(headers, "cookie")?;
    raw.split(';').find_map(|p| p.trim().strip_prefix(NONCE_COOKIE)?.strip_prefix('=')).map(str::to_string)
}

fn redirect(to: &str, cookies: &[String]) -> Response {
    let mut resp = Redirect::to(to).into_response();
    for c in cookies {
        if let Ok(v) = HeaderValue::from_str(c) { resp.headers_mut().append(header::SET_COOKIE, v); }
    }
    resp
}

async fn credentials(st: &AppState) -> Result<(String, String), AppError> {
    let missing = || AppError::BadRequest("Chưa cấu hình Google Client ID và Client Secret.".into());
    let cfg = st.db.run(|conn| linked_repo::get_config(conn, "google")).await?.ok_or_else(missing)?;
    let raw = decrypt_secret(&st.config.master_key, &cfg.client_secret_enc.ok_or_else(missing)?)?;
    Ok((cfg.client_id, String::from_utf8(raw).map_err(|_| missing())?))
}

pub async fn start(State(st): State<AppState>, sess: Option<AuthSession>, headers: HeaderMap, Query(q): Query<StartQuery>) -> Result<Response, AppError> {
    let nonce = random_hex::<16>()?;
    let (tag, purpose) = match q.mode {
        Mode::Link => {
            let sess = sess.ok_or_else(|| AppError::Unauthorized("Cần đăng nhập để liên kết Google.".into()))?;
            if !started_here(&headers) {
                return Err(AppError::Forbidden("Hãy bấm liên kết từ trang Cài đặt của Cascade.".into()));
            }
            ("link", format!("google-link:{}:{}", sess.0.token_hash, sha256_hex(&nonce)))
        }
        Mode::Recover => {
            ensure_recoverable(&st, "google").await?;
            ("recover", format!("google-recover:{}", sha256_hex(&nonce)))
        }
    };
    let (client_id, _) = credentials(&st).await?;
    let state = format!("{tag}.{}", st.auth_flows.issue(&purpose)?);
    let url = format!(
        "{AUTH_URL}?response_type=code&prompt=select_account&scope=openid%20email%20profile&client_id={}&redirect_uri={}&state={}",
        url_encode(&client_id), url_encode(&redirect_uri(&headers, st.config.cookie_secure)), url_encode(&state),
    );
    Ok(redirect(&url, &[nonce_cookie(&nonce, crate::auth::flows::FLOW_TTL, st.config.cookie_secure)]))
}

async fn exchange(st: &AppState, headers: &HeaderMap, code: &str) -> Result<LinkedAccount, AppError> {
    let (client_id, secret) = credentials(st).await?;
    let form = json!({ "grant_type": "authorization_code", "code": code, "client_id": client_id, "client_secret": secret,
        "redirect_uri": redirect_uri(headers, st.config.cookie_secure) });
    let token = post_form(TOKEN_URL, form).await?;
    let access = token.body["access_token"].as_str()
        .ok_or_else(|| AppError::Internal(format!("Google từ chối đổi mã: {}", token.body["error"].as_str().unwrap_or("không rõ"))))?;
    let user = get_json(USER_URL, access).await?.body;
    let sub = user["sub"].as_str().ok_or_else(|| AppError::Internal("Google không trả thông tin tài khoản.".into()))?;
    let handle = user["email"].as_str().or_else(|| user["name"].as_str()).unwrap_or("Google");
    Ok(account("google", sub.into(), handle, user["picture"].as_str()))
}

pub async fn callback(State(st): State<AppState>, sess: Option<AuthSession>, headers: HeaderMap, Query(q): Query<CallbackQuery>) -> Response {
    let secure = st.config.cookie_secure;
    let clear = nonce_cookie("", 0, secure);
    let fail = |why: &str| redirect(&format!("/?auth_error={why}"), &[clear.clone()]);
    let Some(code) = q.code else { return fail("google_denied") };
    let nonce = sha256_hex(&read_nonce(&headers).unwrap_or_default());
    let (mode, purpose, token) = match (q.state.as_deref().and_then(|s| s.split_once('.')), sess) {
        (Some(("link", t)), Some(s)) => (Mode::Link, format!("google-link:{}:{nonce}", s.0.token_hash), t),
        (Some(("recover", t)), _) => (Mode::Recover, format!("google-recover:{nonce}"), t),
        _ => return fail("google_state"),
    };
    if !st.auth_flows.consume(&purpose, token) { return fail("google_state"); }
    let result = match exchange(&st, &headers, &code).await {
        Ok(acc) if mode == Mode::Link => link(&st, acc).await.map(|_| redirect("/?auth=google_linked", &[clear.clone()])),
        Ok(acc) => recover(&st, acc).await
            .map(|s| redirect("/?auth=google_recovered", &[build_cookie(&s.raw_token, ACTIVE_STAGE_TTL, secure), clear.clone()])),
        Err(e) => Err(e),
    };
    result.unwrap_or_else(|e| {
        tracing::warn!("Google OAuth: {e}");
        fail(if matches!(e, AppError::Forbidden(_)) { "google_mismatch" } else { "google_failed" })
    })
}
