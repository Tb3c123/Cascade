//! Đọc phiên factory và dọn bước dở sau khi khởi động lại.
use super::plan::FactoryPlan;
use super::{db_err, FactorySnapshot, FactoryStep};
use crate::auth::unix_now;
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension, Row};

fn step(r: &Row) -> rusqlite::Result<FactoryStep> {
    Ok(FactoryStep {
        id: r.get(0)?, seq: r.get(1)?, round_no: r.get(2)?, stage: r.get(3)?, role: r.get(4)?,
        cli: r.get(5)?, permission: r.get(6)?, worker_id: r.get(7)?, message_id: r.get(8)?,
        status: r.get(9)?, defects: r.get(10)?, summary: r.get(11)?, has_evidence: r.get(12)?,
        started_at: r.get(13)?, ended_at: r.get(14)?,
    })
}

pub fn steps(conn: &Connection, session_id: &str) -> Result<Vec<FactoryStep>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, seq, round_no, stage, role, cli, permission, worker_id, message_id, status, defects,
           summary, evidence_json IS NOT NULL, started_at, ended_at
         FROM crew_steps WHERE session_id = ?1 ORDER BY seq",
    ).map_err(db_err)?;
    let rows = stmt.query_map(params![session_id], step).map_err(db_err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(db_err)
}

fn plan_of(raw: Option<String>, locked_at: Option<i64>) -> Option<FactoryPlan> {
    let mut plan: FactoryPlan = serde_json::from_str(&raw?).ok()?;
    plan.locked_at = locked_at;
    Some(plan)
}

/// Thread còn dây chuyền chưa đóng.
pub fn is_open(conn: &Connection, thread_id: &str) -> Result<bool, AppError> {
    Ok(get_latest(conn, thread_id)?.is_some_and(|s| !matches!(s.status.as_str(), "done" | "cancelled")))
}

/// `waiting_po` chỉ có ở JSON: DB giữ 4 giá trị cũ để không vỡ ràng buộc `CHECK` của bản trước.
pub fn get(conn: &Connection, session_id: &str) -> Result<FactorySnapshot, AppError> {
    let mut snap = conn.query_row(
        "SELECT id, thread_id, title, mode, rev, status, max_rounds, gate, stop_reason, created_at, updated_at,
           plan_json, plan_locked_at, deliver_approved_at,
           source_thread_id, plan_snapshot_path
         FROM crew_sessions WHERE id = ?1 AND mode = 'factory'",
        params![session_id],
        |r| Ok(FactorySnapshot {
            session_id: r.get(0)?, thread_id: r.get(1)?, title: r.get(2)?, mode: r.get(3)?, rev: r.get(4)?,
            status: r.get(5)?, round: 1, max_rounds: r.get(6)?, gate: r.get(7)?, stop_reason: r.get(8)?,
            started_at: r.get(9)?, updated_at: r.get(10)?, steps: Vec::new(),
            plan: plan_of(r.get(11)?, r.get(12)?), deliver_approved_at: r.get(13)?,
            source_thread_id: r.get(14)?, plan_snapshot_path: r.get(15)?,
        }),
    ).optional().map_err(db_err)?.ok_or_else(|| AppError::NotFound("Không tìm thấy phiên Factory.".into()))?;
    if matches!(snap.status.as_str(), "done" | "cancelled") {
        snap.gate = None;
    } else if snap.status == "active" && snap.gate.is_some() {
        snap.status = "waiting_po".into();
    }
    snap.steps = steps(conn, session_id)?;
    snap.round = snap.steps.iter().map(|s| s.round_no).max().unwrap_or(1).max(1);
    Ok(snap)
}

pub fn latest_id(conn: &Connection, thread_id: &str) -> Result<Option<String>, AppError> {
    conn.query_row(
        "SELECT id FROM crew_sessions WHERE thread_id = ?1 AND mode = 'factory'
         ORDER BY created_at DESC, rowid DESC LIMIT 1",
        params![thread_id], |r| r.get(0),
    ).optional().map_err(db_err)
}

pub fn get_latest(conn: &Connection, thread_id: &str) -> Result<Option<FactorySnapshot>, AppError> {
    latest_id(conn, thread_id)?.map(|id| get(conn, &id)).transpose()
}

/// Phiên được chỉ định (hoặc mới nhất) phải là factory và thuộc đúng Thread.
pub fn owned(conn: &Connection, thread_id: &str, session_id: Option<&str>) -> Result<FactorySnapshot, AppError> {
    let missing = || AppError::NotFound("Không tìm thấy phiên Factory.".into());
    let id = match session_id {
        Some(id) => id.to_string(),
        None => latest_id(conn, thread_id)?.ok_or_else(missing)?,
    };
    let snap = get(conn, &id)?;
    if snap.thread_id != thread_id { return Err(missing()); }
    Ok(snap)
}

/// Khởi động lại server: worker đã mất, bước `running` thành `interrupted`.
pub fn interrupt_running(conn: &Connection) -> Result<usize, AppError> {
    let now = unix_now();
    let tx = conn.unchecked_transaction().map_err(db_err)?;
    tx.execute(
        "UPDATE crew_sessions SET rev = rev + 1, updated_at = ?1
         WHERE id IN (SELECT session_id FROM crew_steps WHERE status = 'running')",
        params![now],
    ).map_err(db_err)?;
    let n = tx.execute("UPDATE crew_steps SET status = 'interrupted', ended_at = ?1 WHERE status = 'running'",
        params![now]).map_err(db_err)?;
    tx.commit().map_err(db_err)?;
    Ok(n)
}
