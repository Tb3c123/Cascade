//! CRUD Agent của phòng. Cấu hình cục bộ chỉ Host ghi và đọc; sự kiện WS không kèm nó.
use super::super::input::{new_id, Input};
use super::super::peer::Peer;
use super::agent_input::{apply, AgentReq};
use crate::auth::unix_now;
use crate::db::rooms::work::agents::{self, Agent, AgentView, Local};
use crate::db::rooms::Member;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};

fn owner_or_host(me: &Member, agent: &Agent) -> Result<(), AppError> {
    if me.role == "host" || me.id == agent.owner_member_id {
        return Ok(());
    }
    Err(AppError::Forbidden("Chỉ chủ Agent hoặc Host mới sửa được.".into()))
}

async fn save(st: &AppState, agent: Agent, local: Option<Local>) -> Result<AgentView, AppError> {
    let (row, cfg) = (agent.clone(), local.clone());
    st.db.run(move |c| agents::save(c, &row, cfg.as_ref())).await?;
    st.rooms.publish(&agent.room_id, json!({ "type": "agent_upserted", "agent": agent }));
    Ok(AgentView { agent, local })
}

pub async fn list(State(st): State<AppState>, Peer(me): Peer) -> Result<Json<Value>, AppError> {
    let is_host = me.role == "host";
    let list = st.db.run(move |c| agents::views(c, &me.room_id, is_host)).await?;
    Ok(Json(json!({ "agents": list })))
}

pub async fn create(
    State(st): State<AppState>,
    Peer(me): Peer,
    Input(req): Input<AgentReq>,
) -> Result<(StatusCode, Json<AgentView>), AppError> {
    let is_host = me.role == "host";
    let mut agent = Agent {
        id: new_id("ag")?, room_id: me.room_id, owner_member_id: me.id, name: String::new(),
        role: "dev".into(), cli_label: "claude".into(), enabled: true, created_at: unix_now(),
    };
    let mut local = Local::default();
    apply(&st.config, &mut agent, &mut local, req)?;
    if agent.name.is_empty() {
        return Err(AppError::BadRequest("Tên Agent không được để trống.".into()));
    }
    Ok((StatusCode::CREATED, Json(save(&st, agent, is_host.then_some(local)).await?)))
}

pub async fn update(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((_, agent_id)): Path<(String, String)>,
    Input(req): Input<AgentReq>,
) -> Result<Json<AgentView>, AppError> {
    let room = me.room_id.clone();
    let (mut agent, local) = st
        .db
        .run(move |c| Ok((agents::get(c, &room, &agent_id)?, agents::local(c, &agent_id)?)))
        .await?;
    owner_or_host(&me, &agent)?;
    let mut local = local.unwrap_or_else(|| Local { cli: agent.cli_label.clone(), ..Local::default() });
    apply(&st.config, &mut agent, &mut local, req)?;
    Ok(Json(save(&st, agent, (me.role == "host").then_some(local)).await?))
}

pub async fn remove(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((_, agent_id)): Path<(String, String)>,
) -> Result<StatusCode, AppError> {
    let (room, aid, caller) = (me.room_id.clone(), agent_id.clone(), me.clone());
    st.db
        .run(move |c| {
            owner_or_host(&caller, &agents::get(c, &room, &aid)?)?;
            agents::delete(c, &aid)
        })
        .await?;
    st.rooms.publish(&me.room_id, json!({ "type": "agent_removed", "agent_id": agent_id }));
    Ok(StatusCode::NO_CONTENT)
}
