//! Ảnh chụp trạng thái phòng (giữ trường 0.24.x, thêm phần của giao thức 2).
use super::peer::Peer;
use crate::db::rooms::work::{self, agents, runs, Issue};
use crate::db::rooms::{self, members, messages, tasks, Channel, Member, Message, Room, Task};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::Json;
use serde::Serialize;

const SNAPSHOT_RUNS: i64 = 20;

#[derive(Serialize)]
pub struct Snapshot {
    protocol_version: u32,
    room: Room,
    channels: Vec<Channel>,
    members: Vec<Member>,
    online_member_ids: Vec<String>,
    messages: Vec<Message>,
    tasks: Vec<Task>,
    issues: Vec<Issue>,
    agents: Vec<agents::AgentView>,
    runs: Vec<runs::Run>,
}

pub async fn load_snapshot(st: &AppState, room_id: String, is_host: bool) -> Result<Snapshot, AppError> {
    let online = st.rooms.online(&room_id);
    st.db
        .run(move |c| {
            let mut room = rooms::get_room(c, &room_id)?;
            if !is_host {
                room.invite_code = None;
            }
            Ok(Snapshot {
                protocol_version: 2,
                room,
                channels: rooms::list_channels(c, &room_id)?,
                members: members::list_for(c, &room_id)?,
                online_member_ids: online,
                messages: messages::recent(c, &room_id)?,
                tasks: tasks::list_for(c, &room_id)?,
                issues: work::list_for(c, &room_id)?,
                agents: agents::views(c, &room_id, is_host)?,
                runs: runs::recent(c, &room_id, SNAPSHOT_RUNS)?,
            })
        })
        .await
}

pub async fn snapshot(State(st): State<AppState>, Peer(me): Peer) -> Result<Json<Snapshot>, AppError> {
    let is_host = me.role == "host";
    Ok(Json(load_snapshot(&st, me.room_id, is_host).await?))
}
