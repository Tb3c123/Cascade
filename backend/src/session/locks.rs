//! Khóa theo chat: gửi tin, nén và dọn phiên không được chen vào nhau.

use crate::error::AppError;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct RolloverLocks(Arc<Mutex<HashSet<String>>>);

pub struct RolloverTicket {
    locks: RolloverLocks,
    thread_id: String,
}

impl RolloverLocks {
    pub fn acquire(&self, thread_id: &str) -> Result<RolloverTicket, AppError> {
        let mut busy = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if !busy.insert(thread_id.to_string()) {
            return Err(AppError::Conflict("Hội thoại này đang được nén hoặc gửi tin, đợi một chút.".into()));
        }
        Ok(RolloverTicket { locks: self.clone(), thread_id: thread_id.to_string() })
    }
}

impl Drop for RolloverTicket {
    fn drop(&mut self) {
        self.locks.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.thread_id);
    }
}
