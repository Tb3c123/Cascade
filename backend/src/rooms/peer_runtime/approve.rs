//! Duyệt tay theo content hash: nhận việc trên Host rồi mở chat cục bộ bị hạn chế.
use super::poller::url;
use super::store::{self, PeerInboxItem};
use super::job::{self, Record, Started, Task};
use super::{http, watch};
use crate::api::rooms::input::Input;
use crate::api::thread_create::{validate_cli_pref, validate_mode};
use crate::auth::middleware::AuthSession;
use crate::db::rooms::work::peer::issue_content_hash;
use crate::db::rooms::{joined, JoinedRoom};
use crate::error::AppError;
use crate::rooms::issue_thread::{ensure_idle, Scope};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct ApproveReq {
    workspace_id: Option<String>,
    cli: String,
    tier: Option<String>,
    execution_mode: Option<String>,
    content_hash: String,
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

/// Lời giao việc chỉ dựng từ bản người dùng đã đọc, không lấy lại nội dung từ Host.
fn prompt(item: &PeerInboxItem) -> String {
    format!(
        "[Issue {code}] {}\nViệc được giao từ phòng nhóm của máy khác.\n\n## Mô tả\n{}\n\n## Nhánh gợi ý\n{}\n\n\
         Làm xong thì tóm tắt ngắn. Nếu có báo cáo, lưu tại .ai/REPORT-{code}.html và nhắc đường dẫn đó.",
        item.title, item.description, item.branch, code = item.issue_code
    )
}

fn scope(item: &PeerInboxItem) -> Scope {
    Scope {
        host_url: item.host_url.clone(), room_id: item.room_id.clone(),
        issue_id: item.issue_id.clone(), agent_id: item.agent_id.clone(),
    }
}

async fn launch(st: &AppState, item: &PeerInboxItem, room: &JoinedRoom, req: ApproveReq) -> Result<Started, AppError> {
    // Hộp chờ không lưu Git của phòng: hỏi Host; không trả lời được thì dùng `main`.
    let base = match http::call(&url(room, "messages?limit=1")?, &room.peer_token, None).await {
        Ok((200, body)) => body["git"]["git_base_branch"].as_str().unwrap_or("").to_string(),
        _ => String::new(),
    };
    let task = Task {
        base,
        title: format!("[{}] {}", item.issue_code, item.title),
        workspace_id: req.workspace_id,
        cli: req.cli,
        tier: req.tier,
        mode: req.execution_mode.unwrap_or_else(|| "auto".into()),
        remote: true,
        ping: false,
        issue: Some(scope(item)),
    };
    let record = Record {
        key: item.run_id.clone(), room_ref: item.room_id.clone(), content_hash: req.content_hash,
        agent_id: item.agent_id.clone(),
    };
    let thread = job::prepare(st, task, record).await?;
    let rid = item.run_id.clone();
    st.db.run(move |c| store::set_status(c, &rid, "approved")).await?;
    job::run(st, thread, prompt(item)).await
}

pub async fn approve(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(run_id): Path<String>,
    Input(req): Input<ApproveReq>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    Ok((StatusCode::CREATED, Json(approve_peer_run(&st, run_id, req).await?)))
}

/// Nhận việc trên Host rồi chạy đúng bản người dùng đã duyệt.
async fn approve_peer_run(st: &AppState, run_id: String, mut req: ApproveReq) -> Result<Value, AppError> {
    validate_cli_pref(&req.cli, req.tier.as_deref().unwrap_or("balanced"))?;
    validate_mode(req.execution_mode.as_deref().unwrap_or("auto"))?;
    let (item, rooms) = st.db.run(move |c| Ok((store::get_pending(c, &run_id)?, joined::list_all(c)?))).await?;
    if item.content_hash != req.content_hash {
        return Err(changed());
    }
    let room = rooms.into_iter().find(|r| r.host_url == item.host_url && r.room_id == item.room_id)
        .ok_or_else(|| AppError::NotFound("Máy này không còn ở trong phòng đó.".into()))?;
    req.workspace_id = req.workspace_id.filter(|w| !w.is_empty()).or_else(|| room.local_workspace_id.clone());
    // Chat của Issue đang bận thì dừng trước khi giữ việc trên Host.
    if !item.issue_id.is_empty() {
        ensure_idle(st, &scope(&item), req.workspace_id.as_deref(), true).await?;
    }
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
        Ok(run) => {
            let out = json!({ "thread_id": run.thread_id, "run_id": run.run_id, "branch": run.branch });
            tokio::spawn(watch::drive(st.clone(), watch::Link { base, token: room.peer_token, run }));
            Ok(out)
        }
        Err(e) => {
            watch::report(&base, &room.peer_token, json!({ "status": "failed", "error": "Máy nhận không mở được lượt chạy." })).await;
            Err(e)
        }
    }
}
