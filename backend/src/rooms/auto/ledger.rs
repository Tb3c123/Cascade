//! Sổ cái `team_ai_ledger`: mỗi tin chỉ tự chạy đúng một lần, kể cả sau lỗi hay khởi động lại.
use crate::db::rooms::{err, list};
use crate::error::AppError;
use rusqlite::{params, Connection};

const DAY: i64 = 24 * 3600;
/// Cửa sổ đếm chuỗi liên tiếp theo (phòng, kênh, người gửi).
const CHAIN_WINDOW: i64 = 6 * 3600;

/// Khóa một lượt; `host_url` rỗng = máy này là Host.
#[derive(Clone, Copy)]
pub struct Key<'a> {
    pub host_url: &'a str,
    pub room_id: &'a str,
    pub msg_id: &'a str,
}

/// Giữ chỗ trước khi chạy; `false` = tin này đã từng được thử.
/// Gọi chung một `db.run` với `decide()` để giới hạn một lượt đồng thời không bị chen.
pub fn try_claim_once(c: &Connection, key: Key, channel_id: &str, sender_member_id: &str, now: i64) -> Result<bool, AppError> {
    let sql = "INSERT OR IGNORE INTO team_ai_ledger (host_url, room_id, msg_id, channel_id, sender_member_id, state, started_at)
        VALUES (?1,?2,?3,?4,?5,'running',?6)";
    let n = c.execute(sql, params![key.host_url, key.room_id, key.msg_id, channel_id, sender_member_id, now]).map_err(err)?;
    Ok(n > 0)
}

pub fn tried(c: &Connection, key: Key) -> Result<bool, AppError> {
    let sql = "SELECT EXISTS (SELECT 1 FROM team_ai_ledger WHERE host_url = ?1 AND room_id = ?2 AND msg_id = ?3)";
    c.query_row(sql, [key.host_url, key.room_id, key.msg_id], |r| r.get(0)).map_err(err)
}

/// Gắn lượt CLI để Kill Switch dừng được. `false` = đã bị dừng trong lúc khởi chạy, bên gọi phải tự dừng.
pub fn attach_run(c: &Connection, key: Key, thread_id: &str, run_id: &str) -> Result<bool, AppError> {
    let sql = "UPDATE team_ai_ledger SET thread_id = ?4, run_id = ?5
        WHERE host_url = ?1 AND room_id = ?2 AND msg_id = ?3 AND state = 'running'";
    let n = c.execute(sql, params![key.host_url, key.room_id, key.msg_id, thread_id, run_id]).map_err(err)?;
    Ok(n > 0)
}

/// Chốt lượt đang chạy. `false` = đã chốt trước đó (ví dụ bị dừng), đừng tính vào chuỗi lỗi.
/// `thread_id` rỗng thì giữ giá trị đã gắn.
#[allow(clippy::too_many_arguments)]
pub fn finish(c: &Connection, key: Key, state: &str, thread_id: &str, plan_hash: &str, error: &str, now: i64) -> Result<bool, AppError> {
    let sql = "UPDATE team_ai_ledger SET state = ?4, thread_id = COALESCE(NULLIF(?5, ''), thread_id),
        plan_hash = ?6, error = ?7, finished_at = ?8 WHERE host_url = ?1 AND room_id = ?2 AND msg_id = ?3 AND state = 'running'";
    let n = c
        .execute(sql, params![key.host_url, key.room_id, key.msg_id, state, thread_id, plan_hash, error, now])
        .map_err(err)?;
    Ok(n > 0)
}

/// Số lượt tự động trong 24 giờ trượt, gộp mọi phòng.
pub fn count_24h(c: &Connection, now: i64) -> Result<i64, AppError> {
    let sql = "SELECT COUNT(*) FROM team_ai_ledger WHERE state != 'skipped' AND started_at > ?1";
    c.query_row(sql, [now - DAY], |r| r.get(0)).map_err(err)
}

pub fn count_chain(c: &Connection, host_url: &str, room_id: &str, channel_id: &str, sender_member_id: &str, now: i64) -> Result<i64, AppError> {
    let sql = "SELECT COUNT(*) FROM team_ai_ledger WHERE host_url = ?1 AND room_id = ?2 AND channel_id = ?3
        AND sender_member_id = ?4 AND state != 'skipped' AND started_at > ?5";
    let args = params![host_url, room_id, channel_id, sender_member_id, now - CHAIN_WINDOW];
    c.query_row(sql, args, |r| r.get(0)).map_err(err)
}

pub fn has_running(c: &Connection) -> Result<bool, AppError> {
    c.query_row("SELECT EXISTS (SELECT 1 FROM team_ai_ledger WHERE state = 'running')", [], |r| r.get(0)).map_err(err)
}

/// `(thread_id, run_id)` của các lượt đang chạy; `room` = `(host_url, room_id)`, `None` là mọi phòng.
pub fn running_threads(c: &Connection, room: Option<(&str, &str)>) -> Result<Vec<(String, String)>, AppError> {
    let sql = "SELECT thread_id, run_id FROM team_ai_ledger WHERE state = 'running'
        AND (?1 IS NULL OR (host_url = ?1 AND room_id = ?2))";
    let (host, id) = room.unzip();
    list(c, sql, params![host, id], |r| Ok((r.get(0)?, r.get(1)?)))
}

/// Đánh dấu dừng và trả các lượt CLI cần hủy.
pub fn stop_running(c: &Connection, room: Option<(&str, &str)>, now: i64) -> Result<Vec<(String, String)>, AppError> {
    let found = running_threads(c, room)?;
    let sql = "UPDATE team_ai_ledger SET state = 'stopped', finished_at = ?3 WHERE state = 'running'
        AND (?1 IS NULL OR (host_url = ?1 AND room_id = ?2))";
    let (host, id) = room.unzip();
    c.execute(sql, params![host, id, now]).map_err(err)?;
    Ok(found)
}
