//! Lịch gắn phòng nhóm: đến giờ tạo Issue, có Agent thì khởi chạy luôn.
use super::models::ScheduleRow;
use super::repo;
use crate::api::rooms::work::{dispatch::dispatch, publish_issue};
use crate::auth::{random_hex, unix_now};
use crate::db::rooms::work::{self, agents, Issue};
use crate::db::rooms::{self, members};
use crate::error::AppError;
use crate::state::AppState;
use rusqlite::Connection;

/// Phòng phải có thật; Agent (nếu chọn) phải thuộc phòng đó. Trả tên Agent.
fn target(c: &Connection, room_id: &str, agent_id: &str) -> Result<String, AppError> {
    rooms::get_room(c, room_id)?;
    if agent_id.is_empty() {
        return Ok(String::new());
    }
    let agent = agents::get(c, room_id, agent_id)?;
    if !agent.enabled {
        return Err(AppError::BadRequest("Agent này đang tắt.".into()));
    }
    Ok(agent.name)
}

pub(super) async fn check(st: &AppState, s: &ScheduleRow) -> Result<(), AppError> {
    let (room, agent) = (s.room_id.clone(), s.agent_id.clone());
    if room.is_empty() {
        if agent.is_empty() { return Ok(()); }
        return Err(AppError::BadRequest("Chọn phòng nhóm trước khi chọn Agent cho lịch.".into()));
    }
    st.db.run(move |c| target(c, &room, &agent).map(|_| ())).await
}

/// Chạy trọn một lần cho lịch gắn phòng và ghi kết quả vào lịch sử.
pub(super) async fn run(st: &AppState, s: &ScheduleRow, run_id: &str) -> Result<String, AppError> {
    let result = open(st, s, run_id).await;
    let (status, error) = match &result { Ok(_) => ("completed", None), Err(e) => ("failed", Some(e.to_string())) };
    let (id, rid) = (s.id.clone(), run_id.to_string());
    if let Err(e) = st.db.run(move |c| repo::mark_run_finish(c, &id, &rid, status, error.as_deref(), unix_now())).await {
        tracing::error!("Không ghi được kết quả lịch chạy: {e}");
    }
    result
}

/// Trả `thread_id` của lượt vừa chạy (rỗng nếu không có chat trên máy này).
async fn open(st: &AppState, s: &ScheduleRow, run_id: &str) -> Result<String, AppError> {
    let (row, id, now) = (s.clone(), format!("is_{}", random_hex::<8>()?), unix_now());
    let (issue, host_id) = st
        .db
        .run(move |c| {
            // Kiểm tra trước để lịch hỏng không đẻ thêm Issue mỗi lần tới giờ.
            let label = target(c, &row.room_id, &row.agent_id)?;
            let host = members::find_host(c, &row.room_id)?.ok_or_else(|| AppError::NotFound("Không tìm thấy phòng.".into()))?;
            let mut issue = Issue::new(id, row.room_id, now);
            issue.title = row.title.chars().take(300).collect();
            issue.description = row.prompt.chars().take(20_000).collect();
            issue.priority = "medium".into();
            (issue.assignee_agent_id, issue.assignee_label) = (row.agent_id, label);
            issue.created_by = "Lịch chạy".into();
            work::insert(c, &mut issue)?;
            Ok((issue, host.id))
        })
        .await?;
    publish_issue(st, &issue);
    let (rid, summary) = (run_id.to_string(), format!("Đã tạo Issue {}", issue.code));
    st.db.run(move |c| repo::set_summary(c, &rid, &summary)).await?;
    if s.agent_id.is_empty() {
        return Ok(String::new());
    }
    Ok(dispatch(st, &s.room_id, &issue.id, &s.agent_id, &host_id, "").await?.thread_id)
}
