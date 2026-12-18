//! Chỉ một phiên terminal mở cùng lúc; giữ thông tin phiên đang mở và cách đóng nó.

use super::Mode;
use crate::auth::unix_now;
use crate::error::AppError;
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;

/// Đóng khi không gõ phím 10 phút.
pub const IDLE_SECS: i64 = 10 * 60;
/// Đóng sau tối đa 30 phút.
pub const MAX_SECS: i64 = 30 * 60;

#[derive(Serialize, Clone, Copy)]
pub struct ActiveView {
    pub mode: Mode,
    pub started_at: i64,
}

struct Active {
    id: u64,
    view: ActiveView,
    stop: Arc<Notify>,
}

static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub struct Claim {
    pub id: u64,
    pub stop: Arc<Notify>,
}

fn guard() -> std::sync::MutexGuard<'static, Option<Active>> {
    ACTIVE.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn active() -> Option<ActiveView> {
    guard().as_ref().map(|a| a.view)
}

pub fn ensure_free() -> Result<(), AppError> {
    match active() {
        Some(_) => Err(AppError::Conflict("Đang có một phiên terminal mở. Đóng phiên đó trước.".into())),
        None => Ok(()),
    }
}

pub fn claim(mode: Mode) -> Result<Claim, AppError> {
    let mut g = guard();
    if g.is_some() {
        return Err(AppError::Conflict("Đang có một phiên terminal mở. Đóng phiên đó trước.".into()));
    }
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let stop = Arc::new(Notify::new());
    *g = Some(Active { id, view: ActiveView { mode, started_at: unix_now() }, stop: stop.clone() });
    Ok(Claim { id, stop })
}

pub fn release(id: u64) {
    let mut g = guard();
    if g.as_ref().is_some_and(|a| a.id == id) {
        *g = None;
    }
}

/// Yêu cầu phiên đang mở tự đóng; trả về có phiên nào để đóng không.
pub fn close_active() -> bool {
    match guard().as_ref() {
        Some(a) => { a.stop.notify_one(); true }
        None => false,
    }
}
