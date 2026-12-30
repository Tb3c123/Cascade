//! Lưu kế hoạch và khóa tuần tự: xong mốc trước mới được sang mốc sau.
use super::plan::{FactoryPlan, DONE, IN_PROGRESS, PENDING};
use super::{db_err, state, FactorySnapshot};
use crate::error::AppError;
use rusqlite::{params, Connection};

fn conflict<T>(msg: impl Into<String>) -> Result<T, AppError> { Err(AppError::Conflict(msg.into())) }

pub fn save(conn: &Connection, session_id: &str, plan: &FactoryPlan) -> Result<(), AppError> {
    let raw = serde_json::to_string(plan).map_err(|e| AppError::Internal(e.to_string()))?;
    conn.execute("UPDATE crew_sessions SET plan_json = ?2 WHERE id = ?1", params![session_id, raw])
        .map(|_| ()).map_err(db_err)
}

/// PO duyệt: đóng băng kế hoạch và mở mốc đầu tiên.
pub fn lock(conn: &Connection, snap: &FactorySnapshot, now: i64) -> Result<(), AppError> {
    let Some(mut plan) = snap.plan.clone() else { return Ok(()) };
    if let Some(first) = plan.milestones.first_mut() { first.status = IN_PROGRESS.into(); }
    conn.execute("UPDATE crew_sessions SET plan_locked_at = ?2 WHERE id = ?1", params![snap.session_id, now])
        .map_err(db_err)?;
    save(conn, &snap.session_id, &plan)
}

/// PO bấm Chốt & Deliver (hoặc Nhận kèm lỗi): ghi mốc duyệt, khép mốc trước deliver nếu còn dở và mở mốc deliver đầu tiên.
pub fn approve_delivery(conn: &Connection, snap: &FactorySnapshot, now: i64) -> Result<(), AppError> {
    conn.execute("UPDATE crew_sessions SET deliver_approved_at = ?2 WHERE id = ?1", params![snap.session_id, now])
        .map_err(db_err)?;
    let Some(mut plan) = snap.plan.clone() else { return Ok(()) };
    for m in &mut plan.milestones {
        if m.stage != "deliver" && m.status != DONE {
            (m.status, m.completed_at) = (DONE.into(), Some(now));
            if m.summary.is_empty() { m.summary = "PO chấp nhận kèm lỗi".into(); }
        }
    }
    let Some(first) = plan.milestones.iter_mut().find(|m| m.stage == "deliver") else { return save(conn, &snap.session_id, &plan) };
    if first.status == PENDING { first.status = IN_PROGRESS.into(); }
    save(conn, &snap.session_id, &plan)
}

/// Kiểm trước khi một bước bắt đầu chạy: không chạy tầng đi trước mốc đang dở.
pub fn check_stage(snap: &FactorySnapshot, stage: &str) -> Result<(), AppError> {
    let Some(plan) = &snap.plan else { return Ok(()) };
    if stage == "deliver" {
        return match snap.deliver_approved_at {
            Some(_) => Ok(()),
            None => conflict("Tầng Deliver chỉ chạy sau khi PO bấm Chốt & Deliver."),
        };
    }
    let rank = |s: &str| state::STAGES.iter().position(|x| *x == s).unwrap_or(0);
    match plan.milestones.iter().find(|m| m.status != DONE) {
        Some(m) if rank(stage) > rank(&m.stage) => conflict(format!(
            "Chưa xong mốc {} (tầng {}), không được nhảy sang tầng {stage}.", m.id, m.stage)),
        _ => Ok(()),
    }
}

/// Agent báo tiến độ mốc; trả kế hoạch mới để ghi.
pub fn advance(snap: &FactorySnapshot, id: &str, status: &str, summary: &str, now: i64) -> Result<FactoryPlan, AppError> {
    if snap.status != "active" {
        return conflict("Chỉ cập nhật mốc khi dây chuyền đã được PO duyệt và không chờ quyết định.");
    }
    let Some(mut plan) = snap.plan.clone() else { return conflict("Dây chuyền này không có kế hoạch mốc.") };
    let k = plan.milestones.iter().position(|m| m.id.eq_ignore_ascii_case(id.trim()))
        .ok_or_else(|| AppError::BadRequest(format!("Không có mốc {id} trong kế hoạch đã khóa.")))?;
    let target = plan.milestones[k].id.clone();
    if let Some(prev) = plan.milestones[..k].iter().find(|m| m.status != DONE) {
        return conflict(format!("Chưa xong mốc trước ({}), không được nhảy cóc sang {target}.", prev.id));
    }
    let approved = snap.deliver_approved_at.is_some();
    let m = &mut plan.milestones[k];
    match status {
        IN_PROGRESS if m.status == DONE => return conflict(format!("Mốc {target} đã xong.")),
        IN_PROGRESS if m.stage == "deliver" && !approved => return conflict("Mốc Deliver chờ PO bấm Chốt & Deliver."),
        IN_PROGRESS => m.status = IN_PROGRESS.into(),
        DONE => {
            if m.status != IN_PROGRESS { return conflict(format!("Chỉ đánh dấu xong mốc đang làm, {target} không ở trạng thái đó.")); }
            let summary: String = summary.trim().chars().take(2000).collect();
            if summary.is_empty() {
                return Err(AppError::BadRequest("Đánh dấu xong mốc cần summary đối chiếu acceptance.".into()));
            }
            (m.status, m.summary, m.completed_at) = (DONE.into(), summary, Some(now));
            if let Some(next) = plan.milestones.get_mut(k + 1) {
                if next.status == PENDING && (next.stage != "deliver" || approved) { next.status = IN_PROGRESS.into(); }
            }
        }
        _ => return Err(AppError::BadRequest("status chỉ nhận in_progress hoặc done.".into())),
    }
    Ok(plan)
}
