//! Duyệt tay theo content hash: nhận việc trên Host rồi mở chat cục bộ bị hạn chế.
use super::poller::url;
use super::store::{self, PeerInboxItem};
use super::job::Started;
use super::{http, watch};
use crate::api::rooms::input::Input;
use crate::api::rooms::work::launch::is_repo;
use crate::api::thread_create::{create_row, validate_cli_pref, validate_mode, CreateThreadReq};
use crate::auth::middleware::AuthSession;
use crate::auth::unix_now;
use crate::db::rooms::work::peer::issue_content_hash;
use crate::db::rooms::{err, joined, JoinedRoom};
use crate::db::thread_repo::ThreadRow;
use crate::error::AppError;
use crate::orchestrator::turn_start::{start_turn, TurnReq};
use crate::rooms::git_target::head;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use rusqlite::params;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct ApproveReq {
    pub(super) workspace_id: Option<String>,
    pub(super) cli: String,
    pub(super) tier: Option<String>,
    pub(super) execution_mode: Option<String>,
    pub(super) content_hash: String,
}

fn changed() -> AppError {
    AppError::Conflict("Nội dung Issue đã thay đổi, hãy đọc lại trước khi duyệt.".into())
}

pub async fn inbox(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    let items = st.db.run(store::pending).await?;
    Ok(Json(json!({ "items": items })))
}

pub async fn dismiss(State(st): State<AppState>, AuthSession(_): AuthSession, Path(run_id): Path<String>) -> Result<StatusCode, AppError> {
    st.db.run(move |c| {
        store::get_pending(c, &run_id)?;
        store::set_status(c, &run_id, "dismissed")
    }).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn open_thread(st: &AppState, item: &PeerInboxItem, room: &JoinedRoom, req: ApproveReq) -> Result<ThreadRow, AppError> {
    let workspace_id = req.workspace_id.filter(|w| !w.is_empty()).or_else(|| room.local_workspace_id.clone());
    let worktree = is_repo(st, workspace_id.as_deref()).await?;
    create_row(st, CreateThreadReq {
        title: format!("[{}] {}", item.issue_code, item.title).chars().take(120).collect(),
        workspace_id,
        execution_mode: req.execution_mode,
        preferred_cli: Some(req.cli),
        preferred_tier: req.tier,
        preferred_model: Some(String::new()),
        preferred_effort: Some(String::new()),
        worktree: Some(worktree),
        is_remote_run: true,
        ..CreateThreadReq::default()
    }).await
}

/// Lời giao việc chỉ dựng từ bản người dùng đã đọc, không lấy lại nội dung từ Host.
fn prompt(item: &PeerInboxItem) -> String {
    format!(
        "[Issue {code}] {}\nViệc được giao từ phòng nhóm của máy khác.\n\n## Mô tả\n{}\n\n## Nhánh gợi ý\n{}\n\n\
         Làm xong thì tóm tắt ngắn. Nếu có báo cáo, lưu tại .ai/REPORT-{code}.html và nhắc đường dẫn đó.",
        item.title, item.description, item.branch, code = item.issue_code
    )
}

async fn launch(st: &AppState, item: &PeerInboxItem, room: &JoinedRoom, req: ApproveReq) -> Result<(ThreadRow, String, String), AppError> {
    let hash = req.content_hash.clone();
    let thread = open_thread(st, item, room, req).await?;
    let (rid, room_id, tid, agent) = (item.run_id.clone(), item.room_id.clone(), thread.id.clone(), item.agent_id.clone());
    st.db.run(move |c| {
        let sql = "INSERT OR REPLACE INTO team_local_runs (run_id, room_ref, thread_id, content_hash, approved_at, agent_id) VALUES (?1,?2,?3,?4,?5,?6)";
        c.execute(sql, params![rid, room_id, tid, hash, unix_now(), agent]).map_err(err)?;
        store::set_status(c, &rid, "approved")
    }).await?;
    let (_, start_head) = head(thread.workspace_path.as_deref().unwrap_or("")).await;
    let turn = start_turn(st.clone(), thread.id.clone(), TurnReq { content: prompt(item), ..TurnReq::default() }).await?;
    Ok((thread, turn.run_id, start_head))
}

pub async fn approve(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(run_id): Path<String>,
    Input(req): Input<ApproveReq>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    Ok((StatusCode::CREATED, Json(approve_peer_run(&st, run_id, req).await?)))
}

/// Đường duy nhất nhận việc, cho cả duyệt tay lẫn auto-claim.
pub(super) async fn approve_peer_run(st: &AppState, run_id: String, req: ApproveReq) -> Result<Value, AppError> {
    validate_cli_pref(&req.cli, req.tier.as_deref().unwrap_or("balanced"))?;
    validate_mode(req.execution_mode.as_deref().unwrap_or("auto"))?;
    let (item, rooms) = st.db.run(move |c| Ok((store::get_pending(c, &run_id)?, joined::list_all(c)?))).await?;
    if item.content_hash != req.content_hash {
        return Err(changed());
    }
    let room = rooms.into_iter().find(|r| r.host_url == item.host_url && r.room_id == item.room_id)
        .ok_or_else(|| AppError::NotFound("Máy này không còn ở trong phòng đó.".into()))?;
    let base = url(&room, &format!("runs/{}", item.run_id))?;
    let (status, body) = http::call(&format!("{base}/claim"), &room.peer_token, Some(json!({}))).await?;
    if status != 200 {
        return Err(http::host_error(status, &body));
    }
    let field = |k: &str| body["issue"][k].as_str().unwrap_or("").to_string();
    let seen = issue_content_hash(&field("title"), &field("description"), &field("branch"));
    if body["content_hash"] != req.content_hash.as_str() || seen != req.content_hash {
        let note = json!({ "status": "cancelled", "error": "Nội dung Issue thay đổi sau khi duyệt" });
        watch::report(&base, &room.peer_token, note).await;
        return Err(changed());
    }
    match launch(st, &item, &room, req).await {
        Ok((thread, local_run, start_head)) => {
            let out = json!({ "thread_id": thread.id, "run_id": local_run, "branch": thread.worktree_branch });
            let branch = thread.worktree_branch.unwrap_or_default();
            let run = Started { thread_id: thread.id, run_id: local_run, branch, start_head };
            tokio::spawn(watch::drive(st.clone(), watch::Link { base, token: room.peer_token, run }));
            Ok(out)
        }
        Err(e) => {
            watch::report(&base, &room.peer_token, json!({ "status": "failed", "error": "Máy nhận không mở được lượt chạy." })).await;
            Err(e)
        }
    }
}
