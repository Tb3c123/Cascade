//! API cho máy Member sở hữu Agent: xem hàng đợi, nhận việc, báo tiến độ và chốt.
use super::super::input::{new_id, optional, Input};
use super::super::peer::Peer;
use super::{publish_issue, publish_run};
use crate::api::integrations::share::sanitize_html;
use crate::auth::unix_now;
use crate::db::rooms::work::artifacts::{self, NewArtifact};
use crate::db::rooms::work::{self, agents, claim, peer, runs, runs::Run};
use crate::db::rooms::{notifications, Member};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::Json;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{json, Value};

const MAX_HTML: usize = 4 * 1024 * 1024;

/// Lượt trong phòng của người gọi, và Agent của lượt phải thuộc chính họ.
fn owned(c: &Connection, me: &Member, id: &str) -> Result<Run, AppError> {
    let run = runs::get(c, &me.room_id, id)?;
    let mine = if run.agent_id.is_empty() {
        claim::claimed_by(c, id)? == me.id
    } else {
        agents::get(c, &me.room_id, &run.agent_id)?.owner_member_id == me.id
    };
    if !mine {
        return Err(AppError::Forbidden("Chỉ máy đã nhận hoặc chủ Agent mới làm được lượt này.".into()));
    }
    Ok(run)
}

fn running(c: &Connection, me: &Member, id: &str) -> Result<Run, AppError> {
    let run = owned(c, me, id)?;
    if run.status != "running" {
        return Err(AppError::Conflict("Phiên chạy không còn ở trạng thái đang chạy.".into()));
    }
    Ok(run)
}

pub async fn queued(State(st): State<AppState>, Peer(me): Peer) -> Result<Json<Value>, AppError> {
    let items = st.db.run(move |c| peer::queued_for(c, &me.room_id, &me.id)).await?;
    Ok(Json(json!({ "items": items })))
}

pub async fn claim(State(st): State<AppState>, Peer(me): Peer, Path((_, id)): Path<(String, String)>) -> Result<Json<Value>, AppError> {
    let (run, issue, sent, hash) = st
        .db
        .run(move |c| {
            let run = owned(c, &me, &id)?;
            let mut issue = work::get(c, &run.room_id, &run.issue_id)?;
            // Lượt xếp hàng trước khi Issue được gán dự án cũng không chạy.
            issue.reject_project()?;
            // Chỉ bản gửi đi mang ghi chú; Issue trong CSDL giữ nguyên mô tả.
            let sent = peer::with_note(&issue.description, &peer::note(c, &id)?);
            let hash = peer::issue_content_hash(&issue.title, &sent, &issue.branch);
            peer::claim(c, &id, &hash, unix_now())?;
            issue.status = "in_progress".into();
            issue.updated_at = unix_now();
            work::update(c, &issue)?;
            let mut out = issue.clone();
            out.description = sent;
            Ok((runs::get(c, &run.room_id, &id)?, issue, out, hash))
        })
        .await?;
    publish_run(&st, &run);
    publish_issue(&st, &issue);
    Ok(Json(json!({ "run": run, "issue": sent, "content_hash": hash })))
}

#[derive(Deserialize)]
pub struct ProgressReq {
    progress: Vec<String>,
}

pub async fn progress(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((_, id)): Path<(String, String)>,
    Input(req): Input<ProgressReq>,
) -> Result<Json<Value>, AppError> {
    let skip = req.progress.len().saturating_sub(50);
    let steps: Vec<String> = req.progress.iter().skip(skip).map(|s| sanitize_html(s).chars().take(200).collect()).collect();
    let json_steps = Value::from(steps).to_string();
    let run = st
        .db
        .run(move |c| {
            running(c, &me, &id)?;
            peer::renew(c, &id, &json_steps, unix_now())?;
            runs::get(c, &me.room_id, &id)
        })
        .await?;
    publish_run(&st, &run);
    Ok(Json(json!({ "cancel_requested": run.cancel_requested })))
}

#[derive(Deserialize)]
pub struct FinishReq {
    status: String,
    summary: Option<String>,
    branch: Option<String>,
    error: Option<String>,
    artifact_title: Option<String>,
    artifact_html: Option<String>,
}

pub async fn finish(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((_, id)): Path<(String, String)>,
    Input(req): Input<FinishReq>,
) -> Result<Json<Run>, AppError> {
    if !["completed", "failed", "cancelled"].contains(&req.status.as_str()) {
        return Err(AppError::BadRequest("Trạng thái phải là completed, failed hoặc cancelled.".into()));
    }
    let clip = |v: Option<String>| sanitize_html(v.unwrap_or_default().trim()).chars().take(2000).collect::<String>();
    let (summary, error) = (clip(req.summary), clip(req.error));
    let branch = optional(req.branch.as_deref().unwrap_or(""), "Tên nhánh", 200)?;
    let title: String = req.artifact_title.unwrap_or_else(|| "Báo cáo".into()).chars().take(200).collect();
    let html = sanitize_html(&req.artifact_html.unwrap_or_default());
    if html.len() > MAX_HTML {
        return Err(AppError::PayloadTooLarge("Báo cáo vượt quá 4 MB.".into()));
    }
    let art_id = if html.trim().is_empty() { String::new() } else { new_id("art")? };
    let (run, issue) = st
        .db
        .run(move |c| {
            let mut run = running(c, &me, &id)?;
            if !art_id.is_empty() {
                let a = NewArtifact { id: &art_id, room_id: &run.room_id, issue_id: &run.issue_id, run_id: &run.id, title: &title, html: &html };
                artifacts::insert(c, &a, unix_now())?;
            }
            (run.status, run.summary, run.branch, run.error, run.artifact_id) = (req.status, summary, branch, error, art_id);
            run.finished_at = Some(unix_now());
            runs::save(c, &run)?;
            let issue = work::settle(c, &run)?;
            // Lượt tự nhận (không Agent) đã báo qua tin trong kênh.
            if !run.agent_id.is_empty() { let _ = notifications::agent_run(c, &run, &issue, &me.display_name); }
            Ok((run, issue))
        })
        .await?;
    publish_run(&st, &run);
    publish_issue(&st, &issue);
    Ok(Json(run))
}
