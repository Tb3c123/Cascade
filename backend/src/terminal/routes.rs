//! Terminal web: xem/đổi cài đặt (bật cần TOTP), cấp vé mở (mỗi lần cần TOTP), WebSocket, đóng phiên.

use crate::auth::middleware::AuthSession;
use crate::auth::session::check_origin;
use crate::error::AppError;
use crate::state::AppState;
#[cfg(unix)]
use crate::terminal::relay::{self, Opened};
use crate::terminal::{self, session, ticket, Mode, Settings};
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap};
use axum::response::Response;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct SettingsReq {
    enabled: bool,
    #[serde(default)]
    full_shell: bool,
    #[serde(default)]
    totp: String,
    /// Bật xong mở luôn: cấp vé ngay bằng mã TOTP vừa kiểm (mỗi mã chỉ dùng một lần).
    #[serde(default)]
    open: Option<Mode>,
}

#[derive(Deserialize)]
pub struct TicketReq {
    totp: String,
    #[serde(default = "login_mode")]
    mode: Mode,
}

fn login_mode() -> Mode { Mode::Login }

#[derive(Deserialize)]
pub struct WsQuery {
    ticket: String,
    #[serde(default)]
    cols: Option<u16>,
    #[serde(default)]
    rows: Option<u16>,
}

fn view(st: &AppState) -> Value {
    let s = terminal::load(&st.config);
    json!({
        "enabled": s.enabled,
        "full_shell": s.full_shell,
        "locked": terminal::locked_by_env(),
        "active": session::active(),
        "idle_secs": session::IDLE_SECS,
        "max_secs": session::MAX_SECS,
        "audit": terminal::recent_audit(&st.config, 8),
    })
}

pub async fn get_terminal(State(st): State<AppState>, AuthSession(_): AuthSession) -> Json<Value> {
    Json(view(&st))
}

pub async fn post_settings(
    State(st): State<AppState>,
    AuthSession(sess): AuthSession,
    headers: HeaderMap,
    Json(req): Json<SettingsReq>,
) -> Result<Json<Value>, AppError> {
    if terminal::locked_by_env() && req.enabled {
        return Err(AppError::Forbidden("Máy chủ đã khóa terminal web (CASCADE_TERMINAL=off).".into()));
    }
    let cur = terminal::load(&st.config);
    let next = Settings { enabled: req.enabled, full_shell: req.enabled && req.full_shell };
    let widens = (next.enabled && !cur.enabled) || (next.full_shell && !cur.full_shell);
    if widens {
        terminal::check_totp(&st, req.totp).await?;
    }
    terminal::save(&st.config, next)?;
    let mode = if next.full_shell { "shell" } else if next.enabled { "login" } else { "off" };
    terminal::audit(&st.config, "settings", mode, &terminal::client_ip(&headers), "");
    let shell_closed = cur.full_shell && !next.full_shell && session::active().is_some_and(|a| a.mode == Mode::Shell);
    if !next.enabled || shell_closed {
        session::close_active();
    }
    let mut out = view(&st);
    let allowed = |m: Mode| next.enabled && (m == Mode::Login || next.full_shell);
    if let Some(mode) = req.open.filter(|m| widens && allowed(*m) && session::active().is_none()) {
        out["ticket"] = json!(ticket::issue(&sess.token_hash, mode)?);
    }
    Ok(Json(out))
}

pub async fn post_ticket(
    State(st): State<AppState>,
    AuthSession(sess): AuthSession,
    Json(req): Json<TicketReq>,
) -> Result<Json<Value>, AppError> {
    let s = terminal::load(&st.config);
    if !s.enabled {
        return Err(AppError::Forbidden("Terminal web đang tắt. Bật trong hộp Quản lý CLI trước.".into()));
    }
    if req.mode == Mode::Shell && !s.full_shell {
        return Err(AppError::Forbidden("Chế độ Shell đầy đủ chưa được bật.".into()));
    }
    session::ensure_free()?;
    terminal::check_totp(&st, req.totp).await?;
    let raw = ticket::issue(&sess.token_hash, req.mode)?;
    Ok(Json(json!({ "ticket": raw, "expires_in": ticket::TICKET_TTL })))
}

pub async fn post_close(AuthSession(_): AuthSession) -> Json<Value> {
    Json(json!({ "closed": session::close_active() }))
}

pub async fn ws_terminal(
    State(st): State<AppState>,
    AuthSession(sess): AuthSession,
    headers: HeaderMap,
    Query(q): Query<WsQuery>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, AppError> {
    if !headers.contains_key(header::ORIGIN) {
        return Err(AppError::Forbidden("Thiếu header Origin.".into()));
    }
    check_origin(&headers)?;
    let mode = ticket::take(&q.ticket, &sess.token_hash)
        .ok_or_else(|| AppError::Forbidden("Vé mở terminal không hợp lệ hoặc đã hết hạn.".into()))?;
    let s = terminal::load(&st.config);
    if !s.enabled || (mode == Mode::Shell && !s.full_shell) {
        return Err(AppError::Forbidden("Terminal web đang tắt.".into()));
    }
    let claim = session::claim(mode)?;
    let claim_id = claim.id;
    let ip = terminal::client_ip(&headers);
    terminal::audit(&st.config, "open", mode.as_str(), &ip, "");
    #[cfg(unix)]
    {
        let opened = Opened {
            claim,
            mode,
            session_hash: sess.token_hash,
            ip,
            cols: q.cols.unwrap_or(100).clamp(20, 400),
            rows: q.rows.unwrap_or(30).clamp(5, 200),
        };
        Ok(upgrade
            .on_failed_upgrade(move |_| session::release(claim_id))
            .on_upgrade(move |socket| relay::run(socket, st, opened)))
    }
    #[cfg(not(unix))]
    {
        let _ = (upgrade, q, sess, ip, mode);
        session::release(claim_id);
        Err(AppError::BadRequest("Terminal web chưa hỗ trợ trên Windows.".into()))
    }
}
