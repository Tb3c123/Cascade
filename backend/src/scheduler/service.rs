//! Tạo, sửa và kiểm tra lịch chạy; dùng chung cho REST công khai và MCP nội bộ.
use super::cron::Cron;
use super::models::{SchedulePatch, ScheduleRow};
use super::repo;
use crate::api::thread_create::{validate_cli_pref, validate_mode};
use crate::auth::{random_hex, unix_now};
use crate::db::thread_repo;
use crate::error::AppError;
use crate::state::AppState;
use crate::workspace::resolve_workspace_cwd_with_linked;

fn bad(msg: &str) -> AppError { AppError::BadRequest(msg.into()) }

fn clean(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub async fn create(st: &AppState, patch: SchedulePatch) -> Result<ScheduleRow, AppError> {
    let now = unix_now();
    let mut row = ScheduleRow::blank(format!("sch_{}", random_hex::<8>()?), now);
    // Lịch mới luôn cần tính giờ chạy, kể cả khi người gọi không gửi `enabled`.
    let enabled = patch.enabled.or(Some(true));
    let chosen = matches!(patch.thread_id, Some(Some(_)));
    apply(&mut row, SchedulePatch { enabled, ..patch }, now)?;
    check_targets(st, &mut row, chosen).await?;
    st.db.run(move |conn| { repo::insert(conn, &row)?; Ok(row) }).await
}

pub async fn update(st: &AppState, id: String, patch: SchedulePatch) -> Result<ScheduleRow, AppError> {
    let now = unix_now();
    // Chỉ kiểm tra dự án và chat khi người dùng đổi chúng, để lịch trỏ tới chat đã xóa vẫn tắt được.
    let moved = patch.workspace_id.is_some() || patch.thread_id.is_some() || patch.thread_mode.is_some()
        || patch.room_id.is_some() || patch.agent_id.is_some();
    let chosen = matches!(patch.thread_id, Some(Some(_)));
    let (id2, first) = (id.clone(), patch.clone());
    let mut draft = st.db.run(move |conn| {
        let mut row = repo::require(conn, &id2)?;
        apply(&mut row, first, now)?;
        Ok(row)
    }).await?;
    if moved { check_targets(st, &mut draft, chosen).await?; }
    // Đọc lại rồi mới ghi: một lần chạy có thể vừa kết thúc và đổi bộ đếm trong lúc kiểm tra workspace.
    st.db.run(move |conn| {
        let mut row = repo::require(conn, &id)?;
        apply(&mut row, patch, now)?;
        if moved { row.workspace_id = draft.workspace_id; }
        repo::save(conn, &row)?;
        Ok(row)
    }).await
}

/// Áp phần sửa lên `row`, kiểm tra hợp lệ và tính lại `next_run_at` khi giờ chạy hoặc trạng thái bật đổi.
fn apply(row: &mut ScheduleRow, p: SchedulePatch, now: i64) -> Result<(), AppError> {
    let old_place = (row.workspace_id.clone(), row.thread_mode.clone());
    let retime = p.cron_expr.is_some() || p.run_once_at.is_some() || p.enabled.is_some();
    if let Some(v) = p.title { row.title = v.trim().into(); }
    if let Some(v) = p.prompt { row.prompt = v.trim().into(); }
    if let Some(v) = p.cli { row.cli = v; }
    if let Some(v) = p.tier { row.tier = v; }
    if let Some(v) = p.execution_mode { row.execution_mode = v; }
    if let Some(v) = p.thread_mode { row.thread_mode = v; }
    if let Some(v) = p.max_runs { row.max_runs = v; }
    if let Some(v) = p.room_id { row.room_id = v.trim().into(); }
    if let Some(v) = p.agent_id { row.agent_id = v.trim().into(); }
    if let Some(v) = p.workspace_id { row.workspace_id = clean(v).filter(|w| w != "sandbox"); }
    // Đổi dự án hoặc đổi kiểu phiên thì chat cố định cũ không còn đúng chỗ.
    if old_place != (row.workspace_id.clone(), row.thread_mode.clone()) { row.thread_id = None; }
    if let Some(v) = p.thread_id { row.thread_id = clean(v); }
    let (cron, once) = (p.cron_expr.map(clean), p.run_once_at);
    if matches!((&cron, once), (Some(Some(_)), Some(Some(_)))) {
        return Err(bad("Chỉ chọn một kiểu lịch: cron_expr hoặc run_once_at."));
    }
    if let Some(v) = cron {
        if v.is_some() { row.run_once_at = None; }
        row.cron_expr = v;
    }
    if let Some(v) = once {
        if v.is_some() { row.cron_expr = None; }
        row.run_once_at = v;
    }
    if let Some(on) = p.enabled {
        if on && !row.enabled {
            row.fail_streak = 0;
            if row.max_runs.is_some_and(|m| row.run_count >= m) { row.run_count = 0; }
        }
        row.enabled = on;
    }
    validate(row)?;
    if retime { row.next_run_at = if row.enabled { Some(next_run(row, now)?) } else { None }; }
    row.updated_at = now;
    Ok(())
}

fn validate(row: &ScheduleRow) -> Result<(), AppError> {
    if row.title.is_empty() { return Err(bad("Tên lịch không được để trống.")); }
    if row.prompt.is_empty() { return Err(bad("Nội dung prompt không được để trống.")); }
    validate_cli_pref(&row.cli, &row.tier)?;
    validate_mode(&row.execution_mode)?;
    if !matches!(row.thread_mode.as_str(), "new" | "reuse") {
        return Err(bad("thread_mode phải là 'new' hoặc 'reuse'."));
    }
    if row.max_runs.is_some_and(|m| m < 1) { return Err(bad("max_runs phải từ 1 trở lên.")); }
    match (&row.cron_expr, row.run_once_at) {
        (Some(expr), _) => Cron::parse(expr).map(|_| ()),
        (None, Some(_)) => Ok(()),
        (None, None) => Err(bad("Cần cron_expr (định kỳ) hoặc run_once_at (chạy một lần).")),
    }
}

fn next_run(row: &ScheduleRow, now: i64) -> Result<i64, AppError> {
    match (&row.cron_expr, row.run_once_at) {
        (Some(expr), _) => Cron::parse(expr)?.next_after(now),
        (None, Some(t)) if t > now + 100 * 366 * 86_400 => Err(bad("run_once_at phải là unix giây, không phải mili giây.")),
        (None, Some(t)) if t > now => Ok(t),
        _ => Err(bad("Giờ hẹn đã qua, hãy chọn thời điểm trong tương lai.")),
    }
}

/// Chat cố định quyết định dự án; không có chat thì dự án phải có thật. `chosen`: người gọi vừa chỉ định chat,
/// nên chat không tồn tại là lỗi; chat cũ đã bị xóa thì bỏ qua vì lần chạy tới sẽ tự tạo chat mới.
async fn check_targets(st: &AppState, row: &mut ScheduleRow, chosen: bool) -> Result<(), AppError> {
    super::room_run::check(st, row).await?;
    if let Some(tid) = row.thread_id.clone().filter(|_| row.thread_mode == "reuse") {
        let found = st.db.run(move |conn| thread_repo::get_thread(conn, &tid)).await?;
        if let Some(thread) = found {
            row.workspace_id = thread.workspace_id;
            return Ok(());
        }
        if chosen { return Err(AppError::NotFound("Không tìm thấy chat cố định của lịch.".into())); }
    }
    if row.workspace_id.is_some() {
        let linked = st.db.run(crate::storage::linked_ws::list).await?;
        let (id, _) = resolve_workspace_cwd_with_linked(&st.config, &linked, row.workspace_id.as_deref(), &row.id)?;
        row.workspace_id = id;
    }
    Ok(())
}
