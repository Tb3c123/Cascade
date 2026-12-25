//! Khởi chạy và dừng lượt Agent trên Host.
use super::super::input::Input;
use super::super::peer::Peer;
use super::{dispatch::dispatch, publish_run};
use crate::db::rooms::work::{runs, runs::Run};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct RunReq {
    agent_id: Option<String>,
}

pub async fn start(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((room_id, issue_id)): Path<(String, String)>,
    Input(req): Input<RunReq>,
) -> Result<(StatusCode, Json<Run>), AppError> {
    me.host_only()?;
    let agent_id = req.agent_id.unwrap_or_default();
    let run = dispatch(&st, &room_id, &issue_id, &agent_id, &me.id, "").await?;
    Ok((StatusCode::CREATED, Json(run)))
}

fn stop_local(st: &AppState, run: &Run) {
    if !run.thread_id.is_empty() && !run.run_id.is_empty() {
        st.runs.stop(&run.thread_id, &run.run_id);
    }
}

pub async fn cancel(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((room_id, id)): Path<(String, String)>,
) -> Result<Json<Run>, AppError> {
    me.host_only()?;
    let run = st
        .db
        .run(move |c| {
            runs::get(c, &room_id, &id)?;
            runs::request_cancel(c, &id)?;
            runs::get(c, &room_id, &id)
        })
        .await?;
    stop_local(&st, &run);
    publish_run(&st, &run);
    Ok(Json(run))
}

/// Phòng sắp bị xóa: dừng mọi lượt còn chạy.
pub(crate) async fn stop_room(st: &AppState, room_id: &str) -> Result<(), AppError> {
    let room = room_id.to_string();
    let list = st.db.run(move |c| runs::recent(c, &room, -1)).await?;
    for run in list.iter().filter(|r| r.status == "running") {
        let id = run.id.clone();
        st.db.run(move |c| runs::request_cancel(c, &id)).await?;
        stop_local(st, run);
    }
    Ok(())
}
