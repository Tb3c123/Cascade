//! Kéo bù tin chat theo `after_seq`: ghi `@ping` nhắm máy này, báo `acked`, đóng ping đã được trả lời, báo chuông.
use super::http;
use super::ping_store::{self, PeerPing};
use super::poller::{safe_id, url};
use crate::db::rooms::{joined, notifications, JoinedRoom};
use crate::error::AppError;
use crate::state::AppState;
use serde::Deserialize;
use serde_json::{json, Value};

const PAGE: usize = 100;
const MAX_PAGES: usize = 10;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Wire {
    id: String,
    seq: i64,
    member_id: String,
    channel_id: String,
    kind: String,
    sender_name: String,
    device_label: String,
    body: String,
    target_member_id: String,
    target_kind: String,
    reply_to_id: String,
    reply_to_member_id: String,
    ping_status: String,
    hold: String,
    created_at: i64,
}

fn ping(room: &JoinedRoom, m: &Wire) -> PeerPing {
    let id = |s: &String| Some(s.clone()).filter(|s| safe_id(s)).unwrap_or_default();
    PeerPing {
        msg_id: m.id.clone(), joined_room_id: room.id.clone(), room_id: room.room_id.clone(),
        room_name: room.room_name.clone(), host_url: room.host_url.clone(), seq: m.seq,
        sender_name: m.sender_name.clone(), device_label: m.device_label.clone(),
        body: m.body.chars().take(20_000).collect(), ping_status: "acked".into(), created_at: m.created_at,
        sender_member_id: id(&m.member_id), channel_id: id(&m.channel_id),
        hold: Some(m.hold.clone()).filter(|h| ["plan_ready", "limit", "stopped"].contains(&h.as_str())).unwrap_or_default(),
    }
}

fn alert(room: &JoinedRoom, m: &Wire, channels: &Value) -> notifications::Chat {
    let name = channels.as_array().into_iter().flatten().find(|c| c["id"] == m.channel_id.as_str())
        .and_then(|c| c["name"].as_str()).unwrap_or(&room.room_name);
    notifications::Chat {
        channel_name: name.chars().take(60).collect(),
        host_url: room.host_url.clone(), room_id: room.room_id.clone(),
        channel_id: Some(&m.channel_id).filter(|c| safe_id(c)).cloned().unwrap_or_default(),
        message_id: m.id.clone(), sender_name: m.sender_name.chars().take(60).collect(),
        body: m.body.chars().take(200).collect(), from_ai: m.kind == "ai",
        pings_me: m.target_member_id == room.member_id, replies_me: m.reply_to_member_id == room.member_id,
    }
}

pub(super) async fn pull(st: &AppState, room: &JoinedRoom) -> Result<(), AppError> {
    let id = room.id.clone();
    let mut after = st.db.run(move |c| joined::last_seen_seq(c, &id)).await?;
    for _ in 0..MAX_PAGES {
        let tail = format!("messages?after_seq={after}&limit={PAGE}");
        let (status, body) = http::call(&url(room, &tail)?, &room.peer_token, None).await?;
        match status {
            200 => {}
            401 | 403 | 404 => return Ok(()),
            _ => return Err(http::host_error(status, &body)),
        }
        let page: Vec<Wire> = body["messages"].as_array().into_iter().flatten()
            .filter_map(|v: &Value| Wire::deserialize(v).ok()).collect();
        crate::rooms::auto::run::sync_halt(st, room, body["ai_halted_at"].as_i64()).await?;
        // Lần kéo đầu đặt mốc chuông bằng tin mới nhất của Host, kể cả khi chưa có tin nào.
        let mark = match body["latest_seq"].as_i64() {
            Some(latest) => {
                let id = room.id.clone();
                Some(st.db.run(move |c| joined::notify_from(c, &id, latest)).await?)
            }
            None => None,
        };
        let Some(last) = page.iter().map(|m| m.seq).max().filter(|s| *s > after) else { break };
        after = last;
        let mine = |m: &&Wire| safe_id(&m.id) && m.target_member_id == room.member_id && m.ping_status != "replied";
        // "Nhắn người" chỉ để đọc và trả lời, không vào hộp chạy bằng AI.
        let found: Vec<PeerPing> = page.iter().filter(mine).filter(|m| m.target_kind != "human").map(|m| ping(room, m)).collect();
        let fresh = |m: &&Wire| safe_id(&m.id) && m.member_id != room.member_id && mark.is_some_and(|from| m.seq > from);
        let alerts: Vec<notifications::Chat> = page.iter().filter(fresh).map(|m| alert(room, m, &body["channels"])).collect();
        let unacked: Vec<String> = page.iter().filter(mine).filter(|m| m.ping_status == "sent").map(|m| m.id.clone()).collect();
        let replies: Vec<String> = page.iter().filter(|m| !m.reply_to_id.is_empty()).map(|m| m.reply_to_id.clone()).collect();
        let (row, pinged) = (room.clone(), !found.is_empty());
        st.db.run(move |c| {
            for p in &found { ping_store::insert(c, p)?; }
            for r in &replies { ping_store::mark_replied(c, &row.host_url, &row.room_id, r)?; }
            for a in alerts { notifications::chat(c, a)?; }
            joined::set_last_seen_seq(c, &row.id, last)
        }).await?;
        for mid in unacked {
            let target = url(room, &format!("messages/{mid}/status"))?;
            if let Err(e) = http::patch(&target, &room.peer_token, json!({ "ping_status": "acked" })).await {
                tracing::debug!("Không báo đã nhận ping: {e}");
            }
        }
        // Sau khi đã báo `acked`, để trạng thái này không đè lượt tự động.
        if pinged { crate::rooms::auto::run::kick(st); }
        if page.len() < PAGE { break; }
    }
    Ok(())
}
