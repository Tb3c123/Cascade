//! Máy Member: đọc trạng thái Issue trên Host để đặt hoặc gỡ `done_at` của chat cục bộ.
use super::http;
use super::poller::url;
use crate::auth::unix_now;
use crate::db::rooms::{issue_threads, joined, JoinedRoom};
use crate::error::AppError;
use crate::state::AppState;

async fn sync_room(st: &AppState, room: JoinedRoom) -> Result<(), AppError> {
    let (status, body) = http::call(&url(&room, "issues")?, &room.peer_token, None).await?;
    if status != 200 {
        return Err(http::host_error(status, &body));
    }
    let Some(issues) = body["issues"].as_array() else {
        return Err(AppError::Internal("Host trả danh sách Issue không hợp lệ.".into()));
    };
    // Chỉ lấy trạng thái; mốc thời gian dùng giờ máy này, không tin giờ Host gửi.
    let states: Vec<(String, bool)> = issues.iter()
        .filter_map(|i| Some((i["id"].as_str()?.to_string(), i["status"].as_str()? == "done")))
        .collect();
    let now = unix_now();
    st.db.run(move |c| {
        for (id, done) in &states {
            issue_threads::set_done_at(c, &room.host_url, &room.room_id, id, done.then_some(now))?;
        }
        Ok(())
    }).await
}

/// Một vòng đồng bộ các phòng có chat theo Issue; phòng lỗi không chặn phòng khác.
pub async fn sync_once(st: &AppState) -> Result<(), AppError> {
    let (open, rooms) = st.db.run(|c| Ok((issue_threads::list_open_rooms(c)?, joined::list_all(c)?))).await?;
    for room in rooms {
        if !open.iter().any(|(host, id)| host == room.host_url.trim_end_matches('/') && *id == room.room_id) {
            continue;
        }
        let name = room.room_name.clone();
        if let Err(e) = sync_room(st, room).await {
            tracing::debug!("Trạng thái Issue phòng {name}: {e}");
        }
    }
    Ok(())
}
