//! Trạng thái Factory gọn (0 token) cho Sidebar và thẻ ngược trong phòng Trao đổi.
use super::{db_err, plan::FactoryPlan};
use crate::error::AppError;
use rusqlite::{params, Connection, Row};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize)]
pub struct ThreadFactoryBadge {
    pub status: String,
    pub gate: Option<String>,
    pub round: i64,
    pub max_rounds: i64,
    pub running_count: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct FactoryDispatchCard {
    pub session_id: String,
    pub target_thread_id: String,
    pub title: String,
    #[serde(flatten)]
    pub state: ThreadFactoryBadge,
    pub goal: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// 5 cột đầu của mọi truy vấn dưới đây, `s` là `crew_sessions`.
const STATE: &str = "s.status, s.gate, s.max_rounds,
  (SELECT COALESCE(MAX(p.round_no), 1) FROM crew_steps p WHERE p.session_id = s.id),
  (SELECT COUNT(*) FROM crew_steps p WHERE p.session_id = s.id AND p.status = 'running')";

/// Cùng quy tắc với ảnh chụp của Dock: đóng thì bỏ cổng, còn cổng thì là chờ PO.
fn badge(r: &Row) -> rusqlite::Result<ThreadFactoryBadge> {
    let (mut status, mut gate): (String, Option<String>) = (r.get(0)?, r.get(1)?);
    if matches!(status.as_str(), "done" | "cancelled") {
        gate = None;
    } else if status == "active" && gate.is_some() {
        status = "waiting_po".into();
    }
    Ok(ThreadFactoryBadge { status, gate, max_rounds: r.get(2)?, round: r.get::<_, i64>(3)?.max(1), running_count: r.get(4)? })
}

/// Map `thread_id` → phiên factory mới nhất của Thread đó.
pub fn all(conn: &Connection) -> Result<HashMap<String, ThreadFactoryBadge>, AppError> {
    // Xếp cũ trước mới sau: phiên mới ghi đè phiên cũ cùng Thread.
    let sql = format!("SELECT {STATE}, s.thread_id FROM crew_sessions s WHERE s.mode = 'factory' ORDER BY s.created_at, s.rowid");
    let mut stmt = conn.prepare(&sql).map_err(db_err)?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(5)?, badge(r)?))).map_err(db_err)?;
    rows.collect::<rusqlite::Result<HashMap<_, _>>>().map_err(db_err)
}

/// Mọi phiên đã điều lệnh đi từ một phòng Trao đổi, mới nhất đứng trước.
pub fn dispatched(conn: &Connection, source: &str) -> Result<Vec<FactoryDispatchCard>, AppError> {
    let sql = format!(
        "SELECT {STATE}, s.id, s.thread_id, s.title, s.plan_json, s.created_at, s.updated_at FROM crew_sessions s
         WHERE s.mode = 'factory' AND s.source_thread_id = ?1 ORDER BY s.created_at DESC, s.rowid DESC");
    let mut stmt = conn.prepare(&sql).map_err(db_err)?;
    let rows = stmt.query_map(params![source], |r| {
        let plan = r.get::<_, Option<String>>(8)?.and_then(|t| serde_json::from_str::<FactoryPlan>(&t).ok());
        Ok(FactoryDispatchCard {
            state: badge(r)?, session_id: r.get(5)?, target_thread_id: r.get(6)?, title: r.get(7)?,
            goal: plan.map(|p| p.goal).unwrap_or_default(), created_at: r.get(9)?, updated_at: r.get(10)?,
        })
    }).map_err(db_err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(db_err)
}
