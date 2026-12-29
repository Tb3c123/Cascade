//! Ảnh chụp trạng thái phòng (giao thức 2).
use super::peer::Peer;
use crate::db::rooms::work::{self, agents, runs, Issue};
use crate::db::rooms::{self, channels, members, messages, projects, Channel, Member, Message, Room};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::Json;
use serde::Serialize;

const SNAPSHOT_RUNS: i64 = 20;

#[derive(Serialize)]
pub struct Snapshot {
    protocol_version: u32,
    /// Tính năng Host hỗ trợ; Host cũ không có trường này.
    features: [&'static str; 2],
    room: Room,
    channels: Vec<Channel>,
    members: Vec<Member>,
    online_member_ids: Vec<String>,
    messages: Vec<Message>,
    issues: Vec<Issue>,
    agents: Vec<agents::AgentView>,
    runs: Vec<runs::Run>,
    projects: Vec<projects::Project>,
}

pub async fn load_snapshot(st: &AppState, room_id: String, is_host: bool) -> Result<Snapshot, AppError> {
    let online = st.rooms.online(&room_id);
    st.db
        .run(move |c| {
            let mut room = rooms::get_room(c, &room_id)?;
            if !is_host {
                room.invite_code = None;
                // Tên thư mục cục bộ của Host không phải việc của máy khác.
                room.workspace_id = None;
            }
            let mut people = members::list_for(c, &room_id)?;
            super::presence::fill(&mut people, &online);
            Ok(Snapshot {
                protocol_version: 2,
                features: ["attachments", "channels"],
                room,
                channels: channels::list_for(c, &room_id)?,
                members: people,
                online_member_ids: online,
                messages: messages::recent(c, &room_id)?,
                issues: work::list_for(c, &room_id)?,
                agents: agents::views(c, &room_id, is_host)?,
                runs: runs::recent(c, &room_id, SNAPSHOT_RUNS)?,
                projects: projects::list_for(c, &room_id)?,
            })
        })
        .await
}

pub async fn snapshot(State(st): State<AppState>, Peer(me): Peer) -> Result<Json<Snapshot>, AppError> {
    let is_host = me.role == "host";
    Ok(Json(load_snapshot(&st, me.room_id, is_host).await?))
}
