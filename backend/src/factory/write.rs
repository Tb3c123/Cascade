//! Ghi phiên factory: tạo phiên, đổi trạng thái/cổng. Mỗi lần đổi đều tăng `rev`.
use super::{db_err, DEFAULT_MAX_ROUNDS, MODE};
use crate::auth::random_hex;
use crate::error::AppError;
use rusqlite::{params, Connection};

/// Giá trị mới của phiên. `status` chỉ thuộc 4 giá trị cũ của `crew_sessions`.
pub struct SessionState<'a> {
    pub status: &'a str,
    pub gate: Option<&'a str>,
    pub stop_reason: Option<&'a str>,
    pub max_rounds: i64,
}

/// Đóng phiên thì các bước còn mở cũng đóng theo.
pub fn save(conn: &Connection, session_id: &str, s: SessionState, now: i64) -> Result<(), AppError> {
    let tx = conn.unchecked_transaction().map_err(db_err)?;
    tx.execute(
        "UPDATE crew_sessions SET status = ?2, gate = ?3, stop_reason = ?4, max_rounds = ?5,
           rev = rev + 1, updated_at = ?6 WHERE id = ?1",
        params![session_id, s.status, s.gate, s.stop_reason, s.max_rounds, now],
    ).map_err(db_err)?;
    if matches!(s.status, "done" | "cancelled") {
        tx.execute(
            "UPDATE crew_steps SET status = 'cancelled', ended_at = ?2
             WHERE session_id = ?1 AND status IN ('pending','running')",
            params![session_id, now],
        ).map_err(db_err)?;
    }
    tx.commit().map_err(db_err)
}

/// Tạo phiên chờ PO duyệt; đề xuất factory cũ chưa duyệt bị thay thế.
pub fn create(
    conn: &Connection, thread_id: &str, title: &str, reason: &str, max_rounds: Option<i64>, now: i64,
) -> Result<String, AppError> {
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::BadRequest("Dây chuyền cần tiêu đề.".into()));
    }
    let max_rounds = max_rounds.unwrap_or(DEFAULT_MAX_ROUNDS);
    if !(1..=DEFAULT_MAX_ROUNDS).contains(&max_rounds) {
        return Err(AppError::BadRequest(format!("max_rounds phải từ 1 đến {DEFAULT_MAX_ROUNDS}.")));
    }
    let running: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM crew_sessions WHERE thread_id = ?1 AND mode = 'factory' AND status = 'active')",
        params![thread_id], |r| r.get(0),
    ).map_err(db_err)?;
    if running {
        return Err(AppError::Conflict("Thread đang có dây chuyền chạy, hãy kết thúc hoặc bỏ trước.".into()));
    }
    conn.execute(
        "UPDATE crew_sessions SET status = 'cancelled', gate = NULL, stop_reason = 'superseded',
           rev = rev + 1, updated_at = ?2 WHERE thread_id = ?1 AND mode = 'factory' AND status = 'proposed'",
        params![thread_id, now],
    ).map_err(db_err)?;
    let id = format!("crew_{}", random_hex::<8>()?);
    conn.execute(
        "INSERT INTO crew_sessions (id, thread_id, title, mode, reason, est_rounds, created_at, updated_at,
           rev, max_rounds, gate) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, 1, ?6, 'plan_approval')",
        params![id, thread_id, title, MODE, reason, max_rounds, now],
    ).map_err(db_err)?;
    Ok(id)
}
