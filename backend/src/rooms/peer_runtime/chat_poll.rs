//! Kéo bù tin chat theo `after_seq`: ghi `@ping` nhắm máy này, báo `acked`, đóng ping đã được trả lời.
use super::http;
use super::ping_store::{self, PeerPing};
use super::poller::{safe_id, url};
use crate::db::rooms::{joined, JoinedRoom};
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
    sender_name: String,
    device_label: String,
    body: String,
    target_member_id: String,
    reply_to_id: String,
    ping_status: String,
    created_at: i64,
}

fn ping(room: &JoinedRoom, m: &Wire) -> PeerPing {
    PeerPing {
        msg_id: m.id.clone(), joined_room_id: room.id.clone(), room_id: room.room_id.clone(),
        room_name: room.room_name.clone(), host_url: room.host_url.clone(), seq: m.seq,
        sender_name: m.sender_name.clone(), device_label: m.device_label.clone(),
        body: m.body.chars().take(20_000).collect(), ping_status: "acked".into(), created_at: m.created_at,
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
        let Some(last) = page.iter().map(|m| m.seq).max().filter(|s| *s > after) else { break };
        after = last;
        let mine = |m: &&Wire| safe_id(&m.id) && m.target_member_id == room.member_id && m.ping_status != "replied";
        let found: Vec<PeerPing> = page.iter().filter(mine).map(|m| ping(room, m)).collect();
        let unacked: Vec<String> = page.iter().filter(mine).filter(|m| m.ping_status == "sent").map(|m| m.id.clone()).collect();
        let replies: Vec<String> = page.iter().filter(|m| !m.reply_to_id.is_empty()).map(|m| m.reply_to_id.clone()).collect();
        let row = room.clone();
        st.db.run(move |c| {
            for p in &found { ping_store::insert(c, p)?; }
            for r in &replies { ping_store::mark_replied(c, &row.host_url, &row.room_id, r)?; }
            joined::set_last_seen_seq(c, &row.id, last)
        }).await?;
        for mid in unacked {
            let target = url(room, &format!("messages/{mid}/status"))?;
            if let Err(e) = http::patch(&target, &room.peer_token, json!({ "ping_status": "acked" })).await {
                tracing::debug!("Không báo đã nhận ping: {e}");
            }
        }
        if page.len() < PAGE { break; }
    }
    Ok(())
}
