//! Vé WebSocket dùng một lần, sống 60 giây, gắn với phiên đăng nhập đã cấp nó.

use super::Mode;
use crate::auth::{random_hex, sha256_hex, unix_now};
use crate::error::AppError;
use std::sync::Mutex;

pub const TICKET_TTL: i64 = 60;

struct Ticket {
    hash: String,
    session_hash: String,
    mode: Mode,
    expires_at: i64,
}

static TICKETS: Mutex<Vec<Ticket>> = Mutex::new(Vec::new());

pub fn issue(session_hash: &str, mode: Mode) -> Result<String, AppError> {
    let raw = random_hex::<24>()?;
    let now = unix_now();
    let mut list = TICKETS.lock().unwrap_or_else(|e| e.into_inner());
    list.retain(|t| t.expires_at > now && t.session_hash != session_hash);
    list.push(Ticket { hash: sha256_hex(&raw), session_hash: session_hash.into(), mode, expires_at: now + TICKET_TTL });
    Ok(raw)
}

/// Lấy vé ra (vé bị xóa dù khớp hay không); chỉ hợp lệ khi còn hạn và đúng phiên.
pub fn take(raw: &str, session_hash: &str) -> Option<Mode> {
    let hash = sha256_hex(raw);
    let now = unix_now();
    let mut list = TICKETS.lock().unwrap_or_else(|e| e.into_inner());
    let pos = list.iter().position(|t| t.hash == hash)?;
    let t = list.swap_remove(pos);
    (t.expires_at > now && t.session_hash == session_hash).then_some(t.mode)
}
