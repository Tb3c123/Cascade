//! Chính sách AI của máy này (`team_ai_policy`) và mốc bỏ qua ping cũ (`team_ai_marks`).
use crate::db::rooms::err;
use crate::error::AppError;
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Policy {
    pub presence: String,
    pub away_plan: bool,
    pub paused: bool,
    /// `seq` lớn nhất lúc bật, chỉ để hiển thị: `seq` đếm riêng từng phòng nên so bằng `room_mark`.
    pub enabled_since_seq: i64,
    /// Lúc bắt đầu được tự chạy; tin cũ hơn bị bỏ qua.
    pub enabled_at: i64,
    pub daily_budget: i64,
    pub soft_limit: i64,
    pub hard_cap: i64,
    pub fail_streak: i64,
    pub updated_at: i64,
}

impl Policy {
    /// Đang được phép tự chạy.
    pub fn armed(&self) -> bool {
        self.presence == "away" && self.away_plan && !self.paused
    }

    pub fn ai_mode(&self) -> &'static str {
        match (self.paused, self.away_plan) {
            (true, _) => "paused",
            (false, true) => "away_plan",
            (false, false) => "manual",
        }
    }
}

pub fn load(c: &Connection) -> Result<Policy, AppError> {
    let sql = "SELECT presence, away_plan, paused, enabled_since_seq, enabled_at, daily_budget, soft_limit,
        hard_cap, fail_streak, updated_at FROM team_ai_policy WHERE id = 1";
    c.query_row(sql, [], |r| {
        Ok(Policy {
            presence: r.get(0)?, away_plan: r.get(1)?, paused: r.get(2)?, enabled_since_seq: r.get(3)?,
            enabled_at: r.get(4)?, daily_budget: r.get(5)?, soft_limit: r.get(6)?, hard_cap: r.get(7)?,
            fail_streak: r.get(8)?, updated_at: r.get(9)?,
        })
    })
    .map_err(err)
}

/// Chụp `seq` hiện có của từng phòng; trả `seq` lớn nhất.
fn mark_rooms(c: &Connection) -> Result<i64, AppError> {
    c.execute_batch(
        "DELETE FROM team_ai_marks;
         INSERT OR REPLACE INTO team_ai_marks (host_url, room_id, seq)
           SELECT '', room_id, MAX(seq) FROM team_messages WHERE issue_id = '' GROUP BY room_id;
         INSERT OR REPLACE INTO team_ai_marks (host_url, room_id, seq)
           SELECT j.host_url, j.room_id, MAX(j.last_seen_seq, COALESCE((SELECT MAX(p.seq) FROM team_peer_pings p
             WHERE p.host_url = j.host_url AND p.room_id = j.room_id), 0)) FROM team_joined_rooms j;",
    )
    .map_err(err)?;
    c.query_row("SELECT COALESCE(MAX(seq), 0) FROM team_ai_marks", [], |r| r.get(0)).map_err(err)
}

pub fn room_mark(c: &Connection, host_url: &str, room_id: &str) -> Result<i64, AppError> {
    let sql = "SELECT COALESCE(MAX(seq), 0) FROM team_ai_marks WHERE host_url = ?1 AND room_id = ?2";
    c.query_row(sql, [host_url, room_id], |r| r.get(0)).map_err(err)
}

/// Ghi phần người dùng chỉnh được. Vừa chuyển sang được tự chạy (bật, đi vắng, bỏ tạm dừng)
/// thì dời mốc để tin đến trước đó không chạy dồn; bỏ tạm dừng cũng xóa chuỗi lỗi.
pub fn save(c: &Connection, mut next: Policy, now: i64) -> Result<Policy, AppError> {
    let old = load(c)?;
    if old.paused && !next.paused {
        next.fail_streak = 0;
    }
    if (next.armed() && !old.armed()) || (next.away_plan && !old.away_plan) {
        next.enabled_since_seq = mark_rooms(c)?;
        next.enabled_at = now;
    }
    next.updated_at = now;
    let sql = "UPDATE team_ai_policy SET presence = ?1, away_plan = ?2, paused = ?3, enabled_since_seq = ?4,
        enabled_at = ?5, daily_budget = ?6, soft_limit = ?7, hard_cap = ?8, fail_streak = ?9, updated_at = ?10 WHERE id = 1";
    c.execute(sql, params![next.presence, next.away_plan, next.paused, next.enabled_since_seq, next.enabled_at,
        next.daily_budget, next.soft_limit, next.hard_cap, next.fail_streak, next.updated_at])
        .map_err(err)?;
    Ok(next)
}

/// Hai lỗi thật liên tiếp thì tự tạm dừng; hết quota/cooldown không tính và không xóa chuỗi.
pub fn record_fail_streak(c: &Connection, is_quota_or_cooldown: bool, failed: bool, now: i64) -> Result<Policy, AppError> {
    if !is_quota_or_cooldown {
        let sql = if failed {
            "UPDATE team_ai_policy SET fail_streak = fail_streak + 1,
               paused = CASE WHEN fail_streak + 1 >= 2 THEN 1 ELSE paused END, updated_at = ?1 WHERE id = 1"
        } else {
            "UPDATE team_ai_policy SET fail_streak = 0, updated_at = ?1 WHERE id = 1"
        };
        c.execute(sql, [now]).map_err(err)?;
    }
    load(c)
}
