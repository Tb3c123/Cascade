//! SQL của `schedules` và `schedule_runs`, kèm luật tự tạm dừng sau mỗi lần chạy.
use super::cron::Cron;
use super::models::{RunRow, ScheduleRow};
use crate::auth::random_hex;
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};

/// Số lần chạy giữ lại trong lịch sử của mỗi lịch.
pub const KEEP_RUNS: usize = 20;
pub const MAX_FAILS: i64 = 3;
const RETRY_BUSY_SECS: i64 = 60;

fn map_err(e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("schedules: {e}"))
}

pub fn insert(conn: &Connection, s: &ScheduleRow) -> Result<(), AppError> {
    conn.execute("INSERT INTO schedules (id, title, prompt, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
        params![s.id, s.title, s.prompt, s.created_at]).map_err(map_err)?;
    save(conn, s)
}

pub fn save(conn: &Connection, s: &ScheduleRow) -> Result<(), AppError> {
    conn.execute(
        "UPDATE schedules SET title=?2, workspace_id=?3, thread_id=?4, thread_mode=?5, cli=?6, tier=?7,
         execution_mode=?8, prompt=?9, cron_expr=?10, run_once_at=?11, enabled=?12, next_run_at=?13, last_run_at=?14,
         last_status=?15, last_thread_id=?16, last_error=?17, fail_streak=?18, max_runs=?19, run_count=?20, updated_at=?21
         WHERE id=?1",
        params![s.id, s.title, s.workspace_id, s.thread_id, s.thread_mode, s.cli, s.tier, s.execution_mode, s.prompt,
            s.cron_expr, s.run_once_at, s.enabled, s.next_run_at, s.last_run_at, s.last_status, s.last_thread_id,
            s.last_error, s.fail_streak, s.max_runs, s.run_count, s.updated_at],
    ).map(|_| ()).map_err(map_err)
}

pub fn get(conn: &Connection, id: &str) -> Result<Option<ScheduleRow>, AppError> {
    conn.query_row("SELECT * FROM schedules WHERE id = ?1", [id], ScheduleRow::from_row).optional().map_err(map_err)
}

pub fn require(conn: &Connection, id: &str) -> Result<ScheduleRow, AppError> {
    get(conn, id)?.ok_or_else(|| AppError::NotFound("Không tìm thấy lịch chạy.".into()))
}

pub fn delete(conn: &Connection, id: &str) -> Result<(), AppError> {
    match conn.execute("DELETE FROM schedules WHERE id = ?1", [id]).map_err(map_err)? {
        0 => Err(AppError::NotFound("Không tìm thấy lịch chạy.".into())),
        _ => Ok(()),
    }
}

pub fn list(conn: &Connection) -> Result<Vec<ScheduleRow>, AppError> {
    let mut stmt = conn.prepare("SELECT * FROM schedules ORDER BY enabled DESC, next_run_at IS NULL, next_run_at, created_at DESC")
        .map_err(map_err)?;
    let rows = stmt.query_map([], ScheduleRow::from_row).map_err(map_err)?;
    rows.collect::<Result<_, _>>().map_err(map_err)
}

pub fn list_due(conn: &Connection, now: i64) -> Result<Vec<ScheduleRow>, AppError> {
    let mut stmt = conn.prepare("SELECT * FROM schedules WHERE enabled = 1 AND next_run_at <= ?1 ORDER BY next_run_at")
        .map_err(map_err)?;
    let rows = stmt.query_map([now], ScheduleRow::from_row).map_err(map_err)?;
    rows.collect::<Result<_, _>>().map_err(map_err)
}

pub fn list_runs(conn: &Connection, schedule_id: &str, limit: usize) -> Result<Vec<RunRow>, AppError> {
    let mut stmt = conn.prepare("SELECT id, schedule_id, thread_id, status, error, started_at, finished_at, summary FROM schedule_runs
        WHERE schedule_id = ?1 ORDER BY started_at DESC, rowid DESC LIMIT ?2").map_err(map_err)?;
    let rows = stmt.query_map(params![schedule_id, limit as i64], |r| Ok(RunRow {
        id: r.get(0)?, schedule_id: r.get(1)?, thread_id: r.get(2)?, status: r.get(3)?,
        error: r.get(4)?, started_at: r.get(5)?, finished_at: r.get(6)?, summary: r.get(7)?,
    })).map_err(map_err)?;
    rows.collect::<Result<_, _>>().map_err(map_err)
}

/// Đã tới giờ thì chuyển sang lần kế tiếp; lịch một lần thì hết. Chưa tới giờ (bấm "Chạy ngay") thì giữ nguyên.
pub fn advance_if_due(s: &mut ScheduleRow, now: i64) {
    if s.next_run_at.is_some_and(|t| t <= now) {
        s.next_run_at = s.cron_expr.as_deref().and_then(|c| Cron::parse(c).ok()?.next_after(now).ok());
    }
}

/// Ghi một lần chạy mới, trả mã lần chạy.
pub fn mark_run_start(conn: &Connection, id: &str, now: i64) -> Result<String, AppError> {
    let mut s = require(conn, id)?;
    advance_if_due(&mut s, now);
    (s.last_run_at, s.last_status, s.last_error) = (Some(now), Some("running".into()), None);
    save(conn, &s)?;
    let run_id = format!("srun_{}", random_hex::<8>()?);
    conn.execute("INSERT INTO schedule_runs (id, schedule_id, status, started_at) VALUES (?1, ?2, 'running', ?3)",
        params![run_id, id, now]).map_err(map_err)?;
    conn.execute("DELETE FROM schedule_runs WHERE schedule_id = ?1 AND status <> 'running' AND rowid NOT IN
        (SELECT rowid FROM schedule_runs WHERE schedule_id = ?1 ORDER BY started_at DESC, rowid DESC LIMIT ?2)",
        params![id, KEEP_RUNS as i64]).map_err(map_err)?;
    Ok(run_id)
}

/// Gắn chat vừa mở vào lần chạy; lịch `reuse` nhớ luôn chat này cho các lần sau.
pub fn attach_thread(conn: &Connection, id: &str, run_id: &str, thread_id: &str) -> Result<(), AppError> {
    conn.execute("UPDATE schedule_runs SET thread_id = ?2 WHERE id = ?1", params![run_id, thread_id]).map_err(map_err)?;
    conn.execute("UPDATE schedules SET last_thread_id = ?2, thread_id = CASE thread_mode WHEN 'reuse' THEN ?2 ELSE thread_id END
        WHERE id = ?1", params![id, thread_id]).map(|_| ()).map_err(map_err)
}

/// Teams Room đã gỡ khỏi lịch: tạm tắt lịch cũ còn gắn phòng để nó không tự chạy CLI trên máy này.
pub fn pause_room_schedules(conn: &Connection, now: i64) -> Result<usize, AppError> {
    conn.execute("UPDATE schedules SET enabled = 0, next_run_at = NULL, updated_at = ?1 WHERE TRIM(room_id) != '' AND enabled = 1",
        [now]).map_err(map_err)
}

/// Người dùng đã sửa lịch thì bỏ dấu phòng cũ, để lần khởi động sau không tắt lại.
pub fn clear_room(conn: &Connection, id: &str) -> Result<(), AppError> {
    conn.execute("UPDATE schedules SET room_id = '', agent_id = '' WHERE id = ?1", [id]).map(|_| ()).map_err(map_err)
}

/// Chốt một lần chạy và quyết định lịch có chạy tiếp không. Lịch đã bị xóa giữa chừng thì bỏ qua.
pub fn mark_run_finish(conn: &Connection, id: &str, run_id: &str, status: &str, error: Option<&str>, now: i64) -> Result<(), AppError> {
    conn.execute("UPDATE schedule_runs SET status = ?2, error = ?3, finished_at = ?4 WHERE id = ?1",
        params![run_id, status, error, now]).map_err(map_err)?;
    let Some(mut s) = get(conn, id)? else { return Ok(()) };
    let once_spent = s.cron_expr.is_none() && s.next_run_at.is_none();
    if status == "skipped" {
        if once_spent && s.enabled { s.next_run_at = Some(now + RETRY_BUSY_SECS); }
    } else {
        s.run_count += 1;
        match status { "failed" => s.fail_streak += 1, "success" | "completed" => s.fail_streak = 0, _ => {} }
        let used_up = s.max_runs.is_some_and(|m| s.run_count >= m);
        if once_spent || used_up || s.fail_streak >= MAX_FAILS { (s.enabled, s.next_run_at) = (false, None); }
    }
    (s.last_status, s.last_error) = (Some(status.into()), error.map(str::to_string));
    save(conn, &s)
}

/// Lần chạy còn dở từ tiến trình trước (khởi động trước `before`) coi như bị ngắt, không tính là lỗi.
pub fn recover_interrupted(conn: &Connection, before: i64, now: i64) -> Result<usize, AppError> {
    let mut stmt = conn.prepare("SELECT schedule_id, id FROM schedule_runs WHERE status = 'running' AND started_at < ?1").map_err(map_err)?;
    let rows: Vec<(String, String)> = stmt.query_map([before], |r| Ok((r.get(0)?, r.get(1)?)))
        .and_then(Iterator::collect).map_err(map_err)?;
    for (id, run) in &rows {
        mark_run_finish(conn, id, run, "cancelled", Some("Bị ngắt do Cascade khởi động lại."), now)?;
    }
    Ok(rows.len())
}

#[cfg(test)]
#[path = "repo_tests.rs"]
mod tests;
