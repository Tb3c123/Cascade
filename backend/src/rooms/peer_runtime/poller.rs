//! Kéo lượt đang chờ từ mọi phòng đã tham gia về hộp chờ duyệt.
use super::http;
use super::store::{self, PeerInboxItem};
use crate::auth::unix_now;
use crate::db::rooms::work::peer::issue_content_hash;
use crate::db::rooms::{joined, JoinedRoom};
use crate::error::AppError;
use crate::rooms::auto::policy;
use crate::state::AppState;
use futures_util::future::join_all;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

/// Mã do Host gửi được ghép vào URL và lời giao việc nên chỉ nhận chữ, số, `_`, `-`.
pub(super) fn safe_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

pub(crate) fn url(room: &JoinedRoom, tail: &str) -> Result<String, AppError> {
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

/// Báo Host máy này còn sống, kèm chính sách cục bộ nếu người dùng đã đặt (chưa đặt thì thân rỗng).
/// Host 0.41 trả 404 thì bỏ qua.
async fn heartbeat(st: &AppState, room: &JoinedRoom) -> Result<(), AppError> {
    let p = st.db.run(policy::load).await?;
    let body = if p.updated_at == 0 { json!({}) } else { json!({ "presence": p.presence, "ai_mode": p.ai_mode() }) };
    http::patch(&url(room, "presence")?, &room.peer_token, body).await?;
    Ok(())
}

async fn visit(st: &AppState, room: JoinedRoom) {
    let name = room.room_name.clone();
    if let Err(e) = heartbeat(st, &room).await {
        tracing::debug!("Nhịp tim phòng {name}: {e}");
    }
    if let Err(e) = super::chat_poll::pull(st, &room).await {
        tracing::debug!("Chat phòng {name}: {e}");
    }
    if let Err(e) = poll_room(st, room).await {
        tracing::debug!("Phòng {name}: {e}");
    }
}

/// Một vòng kéo song song, chờ xong mọi phòng.
pub async fn poll_once(st: &AppState) -> Result<(), AppError> {
    let rooms = st.db.run(joined::list_all).await?;
    join_all(rooms.into_iter().map(|room| visit(st, room))).await;
    Ok(())
}

/// Các phòng đang được kéo dở.
#[derive(Clone, Default)]
pub struct InFlight(Arc<Mutex<HashSet<String>>>);

/// Trả chỗ khi lượt kéo kết thúc, kể cả khi panic.
struct Slot(InFlight, String);

impl InFlight {
    fn claim(&self, id: &str) -> Option<Slot> {
        let fresh = self.0.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string());
        fresh.then(|| Slot(self.clone(), id.to_string()))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0 .0.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.1);
    }
}

/// Vòng nền: không chờ phòng nào, nên Host chết không làm trễ nhịp tim của phòng khác.
pub async fn spawn_round(st: &AppState, busy: &InFlight) -> Result<(), AppError> {
    for room in st.db.run(joined::list_all).await? {
        let Some(slot) = busy.claim(&room.id) else { continue };
        let st = st.clone();
        tokio::spawn(async move {
            let _slot = slot;
            visit(&st, room).await;
        });
    }
    Ok(())
}
