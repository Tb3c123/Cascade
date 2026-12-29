//! Hàm thuần quyết định có tự chạy một `@ping` hay không; xét từ trên xuống.
use super::Policy;

pub struct DecideCtx<'a> {
    pub policy: &'a Policy,
    pub room_ai_halted: bool,
    pub msg_seq: i64,
    /// `created_at` của tin (giờ của Host).
    pub msg_at: i64,
    /// Mốc `seq` của đúng phòng này lúc bật (`policy::room_mark`).
    pub room_mark: i64,
    pub already_tried: bool,
    pub has_running: bool,
    pub count_24h: i64,
    pub chain_count: i64,
    /// Chủ máy đã bấm cho chạy tiếp qua mốc mềm; bộ đếm chuỗi vẫn giữ nguyên.
    pub soft_confirmed: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Skip(&'static str),
    /// Duyệt tay như cũ.
    Manual,
    /// Thử lại ở vòng sau.
    Defer(&'static str),
    HoldLimit(&'static str),
    HoldSoftLimit,
    RunAwayPlan,
}

pub fn decide(ctx: DecideCtx) -> Decision {
    let p = ctx.policy;
    if p.paused || ctx.room_ai_halted {
        Decision::Skip("paused")
    } else if p.presence != "away" || !p.away_plan {
        Decision::Manual
    } else if ctx.msg_seq <= ctx.room_mark || ctx.msg_at < p.enabled_at {
        Decision::Skip("before_enabled")
    } else if ctx.already_tried {
        Decision::Skip("already_tried")
    } else if ctx.has_running {
        Decision::Defer("busy")
    } else if ctx.count_24h >= p.daily_budget {
        Decision::HoldLimit("daily_budget")
    } else if ctx.chain_count >= p.hard_cap {
        Decision::HoldLimit("hard_cap")
    } else if ctx.chain_count >= p.soft_limit && !ctx.soft_confirmed {
        Decision::HoldSoftLimit
    } else {
        Decision::RunAwayPlan
    }
}
