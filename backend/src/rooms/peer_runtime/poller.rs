//! Kéo lượt đang chờ từ mọi phòng đã tham gia về hộp chờ duyệt.
use super::http;
use super::store::{self, PeerInboxItem};
use crate::auth::unix_now;
use crate::db::rooms::work::peer::issue_content_hash;
use crate::db::rooms::{joined, JoinedRoom};
use crate::error::AppError;
use crate::state::AppState;
use serde_json::Value;

/// Mã do Host gửi được ghép vào URL và lời giao việc nên chỉ nhận chữ, số, `_`, `-`.
pub(super) fn safe_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

pub(super) fn url(room: &JoinedRoom, tail: &str) -> Result<String, AppError> {
    if !safe_id(&room.room_id) {
        return Err(AppError::BadRequest("Mã phòng không hợp lệ.".into()));
    }
    Ok(format!("{}/api/rooms/{}/{tail}", room.host_url.trim_end_matches('/'), room.room_id))
}

async fn poll_room(st: &AppState, room: JoinedRoom) -> Result<(), AppError> {
    let (status, body) = http::call(&url(&room, "runs/queued")?, &room.peer_token, None).await?;
    // Bị thu hồi hoặc phòng đã xóa: không còn gì để duyệt.
    let items = match status {
        200 => body["items"].as_array().cloned()
            .ok_or_else(|| AppError::Internal("Host trả dữ liệu hàng đợi không hợp lệ.".into()))?,
        401 | 403 | 404 => Vec::new(),
        _ => return Err(http::host_error(status, &body)),
    };
    let now = unix_now();
    let items: Vec<PeerInboxItem> = items.into_iter()
        .filter_map(|v: Value| serde_json::from_value::<PeerInboxItem>(v).ok())
        .filter(|i| safe_id(&i.run_id) && safe_id(&i.issue_code))
        .map(|mut i| {
            // Tự tính từ nội dung nhận được, không tin hash của Host.
            i.content_hash = issue_content_hash(&i.title, &i.description, &i.branch);
            (i.joined_room_id, i.room_id) = (room.id.clone(), room.room_id.clone());
            (i.room_name, i.host_url, i.fetched_at) = (room.room_name.clone(), room.host_url.clone(), now);
            i
        })
        .collect();
    st.db.run(move |c| {
        for i in &items {
            store::upsert(c, i)?;
        }
        let keep: Vec<String> = items.into_iter().map(|i| i.run_id).collect();
        store::prune(c, &room, &keep)
    }).await
}

/// Một vòng kéo; phòng lỗi không chặn phòng khác.
pub async fn poll_once(st: &AppState) -> Result<(), AppError> {
    for room in st.db.run(joined::list_all).await? {
        let name = room.room_name.clone();
        if let Err(e) = super::chat_poll::pull(st, &room).await {
            tracing::debug!("Chat phòng {name}: {e}");
        }
        if let Err(e) = poll_room(st, room).await {
            tracing::debug!("Phòng {name}: {e}");
        }
    }
    super::auto::claim_pending(st).await
}
