//! Bộ lập lịch chung cho agy, claude, codex: lịch nằm trong SQLite nên sống qua khởi động lại.

pub mod cron;
pub mod models;
pub mod repo;
mod room_run;
pub mod service;
pub mod worker;

use crate::error::AppError;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

/// Các lịch đang chạy; một lịch không bao giờ chạy chồng lên chính nó.
#[derive(Clone, Default)]
pub struct RunningSchedules(Arc<Mutex<HashSet<String>>>);

pub struct RunTicket {
    running: RunningSchedules,
    id: String,
}

impl RunningSchedules {
    pub fn acquire(&self, id: &str) -> Result<RunTicket, AppError> {
        let mut set = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if !set.insert(id.to_string()) {
            return Err(AppError::Conflict("Lịch này đang chạy, hãy đợi lượt hiện tại xong.".into()));
        }
        Ok(RunTicket { running: self.clone(), id: id.to_string() })
    }

    pub fn contains(&self, id: &str) -> bool {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).contains(id)
    }
}

impl Drop for RunTicket {
    fn drop(&mut self) {
        self.running.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.id);
    }
}
