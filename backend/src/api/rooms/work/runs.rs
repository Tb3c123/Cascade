//! Khởi chạy và dừng lượt Agent trên Host.
use super::super::input::{new_id, Input};
use super::super::peer::Peer;
use super::{launch, publish_issue, publish_run, watch};
use crate::auth::{sha256_hex, unix_now};
use crate::db::rooms::work::{self, agents, peer, runs, runs::Run};
use crate::db::rooms::{self, err};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use rusqlite::params;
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
    let (rid, iid) = (room_id.clone(), issue_id.clone());
    let job = st
        .db
        .run(move |c| {
            let issue = work::get(c, &rid, &iid)?;
            let agent_id = req.agent_id.filter(|a| !a.is_empty()).unwrap_or_else(|| issue.assignee_agent_id.clone());
            if agent_id.is_empty() {
                return Err(AppError::BadRequest("Hãy chọn Agent để giao việc.".into()));
            }
            let agent = agents::get(c, &rid, &agent_id)?;
            if !agent.enabled {
                return Err(AppError::BadRequest("Agent này đang tắt.".into()));
            }
            let local = agents::local(c, &agent_id)?;
            let comments = rooms::messages::comments(c, &rid, &iid)?;
            Ok(launch::Job { room: rooms::get_room(c, &rid)?, issue, agent, local, comments })
        })
        .await?;
    let now = unix_now();
    // Agent của máy khác không bao giờ chạy trên Host: chỉ xếp hàng chờ chủ Agent duyệt.
    let remote = job.agent.owner_member_id != me.id;
    let mut run = Run {
        id: new_id("tr")?, issue_id, room_id, agent_id: job.agent.id.clone(), requested_by: me.id,
        status: if remote { "queued" } else { "running" }.into(), progress_json: "[]".into(), created_at: now,
        started_at: (!remote).then_some(now),
        ..Run::default()
    };
    // Giữ chỗ trước khi tạo thread để hai lần bấm không sinh hai phiên.
    let claim = run.clone();
    st.db.run(move |c| runs::insert_exclusive(c, &claim)).await?;
    if remote {
        let (id, hash) = (run.id.clone(), peer::issue_content_hash(&job.issue.title, &job.issue.description, &job.issue.branch));
        st.db.run(move |c| peer::set_hash(c, &id, &hash)).await?;
        publish_run(&st, &run);
        return Ok((StatusCode::CREATED, Json(run)));
    }
    let (thread, prompt) = match launch::prepare(&st, &job).await {
        Ok(v) => v,
        Err(e) => {
            let id = run.id.clone();
            st.db.run(move |c| runs::delete(c, &id)).await?;
            return Err(e);
        }
    };
    run.thread_id = thread.id;
    run.branch = thread.worktree_branch.unwrap_or_default();
    let (row, hash, agent) = (run.clone(), sha256_hex(&prompt), job.agent);
    let issue = st
        .db
        .run(move |c| {
            runs::save(c, &row)?;
            c.execute(
                "INSERT INTO team_local_runs (run_id, room_ref, thread_id, content_hash, approved_at) VALUES (?1,?2,?3,?4,?5)",
                params![row.id, row.room_id, row.thread_id, hash, now],
            )
            .map_err(err)?;
            let mut issue = work::get(c, &row.room_id, &row.issue_id)?;
            issue.status = "in_progress".into();
            issue.assignee_agent_id = agent.id;
            issue.assignee_label = agent.name;
            issue.updated_at = now;
            work::update(c, &issue)?;
            Ok(issue)
        })
        .await?;
    publish_issue(&st, &issue);
    publish_run(&st, &run);
    tokio::spawn(watch::drive(st, run.clone(), prompt));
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
