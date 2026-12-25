//! GitHub Device Flow: không cần callback URL hay client secret.

use super::identity::{account, ensure_recoverable, link, recover, Mode};
use crate::api::auth_routes::active_response;
use crate::auth::flows::DeviceFlow;
use crate::auth::middleware::AuthSession;
use crate::auth::oauth_http::{get_json, post_form};
use crate::auth::session::check_origin;
use crate::auth::unix_now;
use crate::db::linked_repo;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

const DEVICE_URL: &str = "https://github.com/login/device/code";
const TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const USER_URL: &str = "https://api.github.com/user";
const GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

#[derive(Deserialize)]
pub struct StartReq {
    pub mode: Mode,
}

#[derive(Deserialize)]
pub struct PollReq {
    pub device_id: String,
}

fn need_login() -> AppError {
    AppError::Unauthorized("Cần đăng nhập để liên kết GitHub.".into())
}

fn upstream(what: &str) -> AppError {
    AppError::Internal(format!("GitHub {what}. Kiểm tra Client ID và mục Device Flow trong cấu hình OAuth App."))
}

pub async fn start(State(st): State<AppState>, sess: Option<AuthSession>, headers: HeaderMap, Json(req): Json<StartReq>) -> Result<Response, AppError> {
    check_origin(&headers)?;
    let link_session = match req.mode {
        Mode::Link => Some(sess.ok_or_else(need_login)?.0.token_hash),
        Mode::Recover => {
            ensure_recoverable(&st, "github").await?;
            None
        }
    };
    let cfg = st.db.run(|conn| linked_repo::get_config(conn, "github")).await?
        .ok_or_else(|| AppError::BadRequest("Chưa cấu hình GitHub Client ID.".into()))?;
    if !st.auth_flows.has_device_room() {
        return Err(AppError::TooManyRequests { retry_after: 60, message: "Đang có quá nhiều yêu cầu GitHub. Thử lại sau.".into() });
    }
    let r = post_form(DEVICE_URL, json!({ "client_id": cfg.client_id })).await?.body;
    let (Some(device_code), Some(user_code)) = (r["device_code"].as_str(), r["user_code"].as_str()) else {
        return Err(upstream("không cấp mã thiết bị"));
    };
    let (interval, expires_in) = (r["interval"].as_i64().unwrap_or(5).clamp(1, 60), r["expires_in"].as_i64().unwrap_or(900).clamp(60, 900));
    let now = unix_now();
    let device_id = st.auth_flows.add_device(DeviceFlow {
        device_code: device_code.into(),
        client_id: cfg.client_id,
        link_session,
        expires_at: now + expires_in,
        interval,
        next_poll: now,
    })?;
    let uri = r["verification_uri"].as_str().filter(|u| u.starts_with("https://github.com/")).unwrap_or("https://github.com/login/device");
    Ok(Json(json!({ "device_id": device_id, "user_code": user_code, "verification_uri": uri, "interval": interval, "expires_in": expires_in })).into_response())
}

fn pending(interval: i64) -> Response {
    Json(json!({ "status": "pending", "interval": interval })).into_response()
}

pub async fn poll(State(st): State<AppState>, sess: Option<AuthSession>, headers: HeaderMap, Json(req): Json<PollReq>) -> Result<Response, AppError> {
    check_origin(&headers)?;
    let gone = || AppError::Gone("Mã GitHub đã hết hạn. Hãy bắt đầu lại.".into());
    let id = req.device_id;
    let (flow, due) = st.auth_flows.poll_device(&id).ok_or_else(gone)?;
    if flow.link_session.is_some() && flow.link_session != sess.map(|s| s.0.token_hash) {
        return Err(need_login());
    }
    if !due {
        return Ok(pending(flow.interval));
    }
    let form = json!({ "client_id": flow.client_id, "device_code": flow.device_code, "grant_type": GRANT });
    let r = post_form(TOKEN_URL, form).await?.body;
    let Some(token) = r["access_token"].as_str() else {
        return match r["error"].as_str().unwrap_or("") {
            "authorization_pending" => Ok(pending(flow.interval)),
            "slow_down" => {
                let interval = r["interval"].as_i64().unwrap_or(flow.interval + 5).clamp(1, 120);
                st.auth_flows.slow_down(&id, interval);
                Ok(pending(interval))
            }
            other => {
                st.auth_flows.remove_device(&id);
                Err(match other {
                    "expired_token" => gone(),
                    "access_denied" => AppError::Forbidden("Bạn đã từ chối trên GitHub.".into()),
                    _ => upstream("không cấp quyền truy cập"),
                })
            }
        };
    };
    if !st.auth_flows.remove_device(&id) {
        return Err(gone());
    }
    let user: Value = get_json(USER_URL, token).await?.body;
    let (Some(sub), Some(login)) = (user["id"].as_u64(), user["login"].as_str()) else {
        return Err(upstream("không trả thông tin tài khoản"));
    };
    let acc = account("github", sub.to_string(), login, user["avatar_url"].as_str());
    if flow.link_session.is_some() {
        let linked = link(&st, acc).await?;
        return Ok(Json(json!({ "status": "linked", "linked": linked })).into_response());
    }
    Ok(active_response(&recover(&st, acc).await?, st.config.cookie_secure))
}
