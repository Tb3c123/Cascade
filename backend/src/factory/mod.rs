//! Software Factory: phiên `mode='factory'`, các bước `Plan → Dev ↔ QC → Deliver` và cổng chờ PO.

pub mod badge;
pub mod bridge;
pub mod closed;
pub mod crew;
pub mod dispatch;
pub mod emit;
mod handoff;
pub mod internal;
mod packet;
pub mod plan;
pub mod plan_lock;
pub mod repo;
pub mod routes;
pub mod state;
pub mod summary;
pub mod write;

pub use bridge::interrupt_thread;

use crate::error::AppError;
use serde::Serialize;

pub const MODE: &str = "factory";
pub const DEFAULT_MAX_ROUNDS: i64 = 3;

#[derive(Clone, Debug, Serialize)]
pub struct FactoryStep {
    pub id: String,
    pub seq: i64,
    pub round_no: i64,
    pub stage: String,
    pub role: String,
    pub cli: String,
    pub permission: String,
    pub worker_id: Option<String>,
    pub message_id: Option<String>,
    pub status: String,
    pub defects: i64,
    pub summary: String,
    /// Bằng chứng tải riêng qua REST, không nhét vào SSE.
    pub has_evidence: bool,
    pub started_at: i64,
    pub ended_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct FactorySnapshot {
    pub session_id: String,
    pub thread_id: String,
    pub title: String,
    pub mode: String,
    pub rev: i64,
    pub status: String,
    pub round: i64,
    pub max_rounds: i64,
    pub gate: Option<String>,
    pub stop_reason: Option<String>,
    pub started_at: i64,
    pub updated_at: i64,
    pub steps: Vec<FactoryStep>,
    /// `None` = phiên tạo từ bản cũ, không có kế hoạch mốc.
    pub plan: Option<plan::FactoryPlan>,
    pub deliver_approved_at: Option<i64>,
    /// Phòng Trao đổi đã điều lệnh phiên này sang Factory.
    pub source_thread_id: Option<String>,
    pub plan_snapshot_path: Option<String>,
}

pub(crate) fn db_err(e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("factory db: {e}"))
}
