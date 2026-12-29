//! Đọc bối cảnh một ping (tin, Git, dự án cục bộ) ở Host lẫn Member và báo trạng thái ngược lại.
use super::store;
use crate::db::rooms::{self, members, messages, JoinedRoom, Member, Message};
use crate::error::AppError;
use crate::rooms::git_target::GitTarget;
use crate::rooms::peer_runtime::ping_store::{self, PeerPing};
use crate::rooms::peer_runtime::{host_status, http, poller::url, room_of};
use crate::state::AppState;
use serde::Deserialize;
use serde_json::json;

pub(crate) enum Origin {
    Host { me: Member, message: Box<Message> },
    Member(JoinedRoom),
}

pub(crate) struct Source {
    pub git: GitTarget,
    pub workspace_id: Option<String>,
    pub images: usize,
    pub halted: bool,
    pub origin: Origin,
}

/// `None` = tin không còn chờ (đã trả lời, đang làm, không còn trên Host).
pub(crate) async fn load(st: &AppState, p: &PeerPing) -> Result<Option<Source>, AppError> {
    if p.host_url.is_empty() {
        let (rid, mid) = (p.room_id.clone(), p.msg_id.clone());
        let (room, me, message, halted, p2) = {
            let p = p.clone();
            st.db.run(move |c| {
                let me = members::find_host(c, &rid)?.ok_or_else(|| AppError::NotFound("Phòng không còn máy Host.".into()))?;
                Ok((rooms::get_room(c, &rid)?, me, messages::get(c, &rid, &mid)?, store::halted(c, &p)?, p))
            }).await?
        };
        if message.ping_status == "replied" || message.target_member_id != me.id || p2.msg_id != message.id {
            return Ok(None);
        }
        let git = GitTarget::of(&room);
        let images = message.attachments.len();
        return Ok(Some(Source { git, workspace_id: room.workspace_id, images, halted, origin: Origin::Host { me, message: Box::new(message) } }));
    }
    let room = room_of(st, &p.joined_room_id).await?;
    let tail = format!("messages?after_seq={}&limit=1", p.seq - 1);
    let (status, body) = http::call(&url(&room, &tail)?, &room.peer_token, None).await?;
    if status != 200 {
        return Err(http::host_error(status, &body));
    }
    let fresh = &body["messages"][0];
    if fresh["id"] != p.msg_id.as_str() || fresh["body"].as_str() != Some(p.body.as_str()) {
        return Ok(None);
    }
    if fresh["ping_status"] == "replied" {
        let id = p.msg_id.clone();
        st.db.run(move |c| ping_store::set_status(c, &id, "replied")).await?;
        return Ok(None);
    }
    Ok(Some(Source {
        git: GitTarget::deserialize(&body["git"]).unwrap_or_default(),
        workspace_id: room.local_workspace_id.clone(),
        images: fresh["attachments"].as_array().map_or(0, Vec::len),
        halted: body["ai_halted_at"].is_i64(),
        origin: Origin::Member(room),
    }))
}

/// Cho phòng thấy trạng thái đã ghi trong CSDL: Host phát tin, Member gửi PATCH. Không kèm nội dung.
pub(crate) async fn announce(st: &AppState, p: &PeerPing, status: &str, hold: &str) {
    if p.host_url.is_empty() {
        let (rid, mid) = (p.room_id.clone(), p.msg_id.clone());
        if let Ok(message) = st.db.run(move |c| messages::get(c, &rid, &mid)).await {
            st.rooms.publish(&p.room_id, json!({ "type": "message_updated", "message": message }));
        }
        return;
    }
    let Ok(room) = room_of(st, &p.joined_room_id).await else { return };
    if hold.is_empty() {
        host_status(&room, &p.msg_id, status).await;
        return;
    }
    let Ok(target) = url(&room, &format!("messages/{}/status", p.msg_id)) else { return };
    if let Err(e) = http::patch(&target, &room.peer_token, json!({ "ping_status": status, "hold": hold })).await {
        tracing::debug!("Không báo được trạng thái giữ: {e}");
    }
}
