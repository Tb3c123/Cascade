//! Lịch gắn phòng nhóm: đến giờ tạo Issue trong phòng; máy nào muốn làm thì tự nhận.
use super::models::ScheduleRow;
use super::repo;
use crate::api::rooms::work::publish_issue;
use crate::auth::{random_hex, unix_now};
use crate::db::rooms::work::{self, Issue};
use crate::db::rooms;
use crate::error::AppError;
use crate::state::AppState;

/// Phòng (nếu chọn) phải có thật. `agent_id` còn trong lịch cũ được bỏ qua.
pub(super) async fn check(st: &AppState, s: &ScheduleRow) -> Result<(), AppError> {
    let room = s.room_id.clone();
    if room.is_empty() {
        return Ok(());
    }
    st.db.run(move |c| rooms::get_room(c, &room).map(|_| ())).await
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

/// Lịch phòng không mở chat nào trên máy này nên `thread_id` luôn rỗng.
async fn open(st: &AppState, s: &ScheduleRow, run_id: &str) -> Result<String, AppError> {
    let (row, id, now) = (s.clone(), format!("is_{}", random_hex::<8>()?), unix_now());
    let issue = st
        .db
        .run(move |c| {
            // Kiểm tra trước để lịch hỏng không đẻ thêm Issue mỗi lần tới giờ.
            rooms::get_room(c, &row.room_id)?;
            let mut issue = Issue::new(id, row.room_id, now);
            issue.title = row.title.chars().take(300).collect();
            issue.description = row.prompt.chars().take(20_000).collect();
            issue.priority = "medium".into();
            issue.created_by = "Lịch chạy".into();
            work::insert(c, &mut issue)?;
            Ok(issue)
        })
        .await?;
    publish_issue(st, &issue);
    let (rid, summary) = (run_id.to_string(), format!("Đã tạo Issue {}", issue.code));
    st.db.run(move |c| repo::set_summary(c, &rid, &summary)).await?;
    Ok(String::new())
}
