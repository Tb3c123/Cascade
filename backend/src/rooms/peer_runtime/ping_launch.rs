//! Mở phiên và khởi chạy một `@ping`: đọc lại tin trên Host, kiểm Git Target, dựng lời giao việc.
use super::http;
use super::job::{self, Record, RunOpts, Started, Task};
use super::ping_store::{self, PeerPing};
use super::poller::url;
use crate::api::rooms::input::new_id;
use crate::db::rooms::JoinedRoom;
use crate::error::AppError;
use crate::rooms::git_target::{directive, local_origin, GitTarget, Seen};
use crate::rooms::image_note;
use crate::state::AppState;
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct PingReq {
    /// Tin + Git Target người dùng đang xem; thiếu (giao diện cũ) thì không so.
    seen: Option<Seen>,
    #[serde(flatten)]
    opts: RunOpts,
}

/// Trả kèm kênh của tin trên Host (rỗng nếu Host không trả đúng tin này).
pub(super) async fn launch(st: &AppState, room: &JoinedRoom, ping: &PeerPing, req: PingReq) -> Result<(Started, String), AppError> {
    let mut opts = req.opts;
    opts.workspace_id = opts.workspace_id.filter(|w| !w.is_empty()).or_else(|| room.local_workspace_id.clone());
    let (cli, mode) = opts.check(st, "edit").await?;
    // Đọc lại đúng tin này: được cả Git hiện tại của phòng lẫn trạng thái mới nhất trên Host.
    let tail = format!("messages?after_seq={}&limit=1", ping.seq - 1);
    let (status, body) = http::call(&url(room, &tail)?, &room.peer_token, None).await?;
    if status != 200 {
        return Err(http::host_error(status, &body));
    }
    let fresh = &body["messages"][0];
    if fresh["id"] == ping.msg_id.as_str() && fresh["ping_status"] == "replied" {
        let id = ping.msg_id.clone();
        st.db.run(move |c| ping_store::set_status(c, &id, "replied")).await?;
        return Err(ping_store::busy("replied"));
    }
    let git = GitTarget::deserialize(&body["git"]).unwrap_or_default();
    let hash = git.content_hash("ping", &room.room_id, &ping.msg_id, "", &ping.body, "");
    if req.seen.is_some_and(|s| s.content_hash("ping", &room.room_id, &ping.msg_id) != hash) {
        return Err(AppError::Conflict("Nội dung tin hoặc Git của phòng đã thay đổi, hãy tải lại rồi chạy.".into()));
    }
    let origin = local_origin(st, opts.workspace_id.as_deref()).await;
    // Chỉ tin số ảnh và kênh khi Host trả đúng tin này.
    let same = fresh["id"] == ping.msg_id.as_str();
    let images = fresh["attachments"].as_array().filter(|_| same).map_or(0, Vec::len);
    let channel = fresh["channel_id"].as_str().filter(|_| same).unwrap_or("").to_string();
    let prompt = format!(
        "[Ping phòng {}] {} nhắn cho máy này:\n\n{}{}{}\n\nLàm xong thì tóm tắt ngắn.",
        ping.room_name, ping.sender_name, ping.body, image_note(images), directive(&git, &room.room_id, &format!("ping-{}", ping.seq), &origin)
    );
    let title = format!("[Ping] {}", ping.body.lines().next().unwrap_or(""));
    // Mỗi lần thử một mã riêng, không đè dòng của lần chạy trước.
    let record = Record { key: new_id("pa")?, room_ref: room.room_id.clone(), content_hash: hash, agent_id: String::new() };
    let task = Task { title, workspace_id: opts.workspace_id, cli, mode, remote: true, ping: true, base: git.git_base_branch, ..Task::default() };
    Ok((job::start(st, task, record, prompt).await?, channel))
}
