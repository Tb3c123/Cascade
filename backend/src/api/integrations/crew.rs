//! REST cho Bàn tròn (Crew): đọc ảnh chụp, đề xuất, duyệt, nhắn tin, cập nhật ghế.

use crate::auth::middleware::AuthSession;
use crate::auth::unix_now;
use crate::db::crew_repo::{self, CrewMessage, CrewSnapshot, MemberPatch, PlanInput};
use crate::db::thread_repo;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::Json;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct ApproveReq {
    pub session_id: String,
    pub action: String,
}

/// `session_id` bỏ trống thì lấy phiên mới nhất của Thread.
#[derive(Deserialize)]
pub struct MessageReq {
    pub session_id: Option<String>,
    pub from_name: String,
    pub to_name: String,
    pub kind: String,
    pub content: String,
}

#[derive(Deserialize)]
pub struct MemberReq {
    pub session_id: Option<String>,
    #[serde(flatten)]
    pub patch: MemberPatch,
}

#[derive(Serialize)]
pub struct MessageRes {
    #[serde(flatten)]
    pub message: CrewMessage,
    pub escalated: bool,
}

pub(super) fn require_thread(conn: &Connection, id: &str) -> Result<(), AppError> {
    thread_repo::get_thread(conn, id)?
        .map(|_| ())
        .ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))
}

pub(super) fn snapshot(conn: &Connection, thread_id: &str) -> Result<CrewSnapshot, AppError> {
    crew_repo::get_latest(conn, thread_id)?
        .ok_or_else(|| AppError::NotFound("Thread chưa có phiên Bàn tròn.".into()))
}

/// Phiên đang thao tác phải thuộc đúng Thread trên URL.
fn session_of(conn: &Connection, thread_id: &str, wanted: Option<String>) -> Result<String, AppError> {
    let Some(sid) = wanted else {
        return Ok(snapshot(conn, thread_id)?.session.id);
    };
    let owned: bool = conn
        .query_row("SELECT EXISTS (SELECT 1 FROM crew_sessions WHERE id = ?1 AND thread_id = ?2)",
            [sid.as_str(), thread_id], |r| r.get(0))
        .map_err(|e| AppError::Internal(format!("crew session owner: {e}")))?;
    owned.then_some(sid).ok_or_else(|| AppError::NotFound("Không tìm thấy phiên Bàn tròn.".into()))
}

pub async fn get_crew(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>)
    -> Result<Json<Option<CrewSnapshot>>, AppError> {
    st.db.run(move |conn| {
        require_thread(conn, &id)?;
        crew_repo::get_latest(conn, &id)
    }).await.map(Json)
}

pub(super) async fn do_propose(st: &AppState, id: String, req: PlanInput) -> Result<CrewSnapshot, AppError> {
    st.db.run(move |conn| {
        require_thread(conn, &id)?;
        crew_repo::propose(conn, &id, req, unix_now())?;
        snapshot(conn, &id)
    }).await
}

pub(super) async fn do_message(st: &AppState, id: String, req: MessageReq) -> Result<MessageRes, AppError> {
    let tid = id.clone();
    let (message, escalated, kb_note) = st.db.run(move |conn| {
        let sid = session_of(conn, &id, req.session_id)?;
        let (message, escalated) = crew_repo::post_message(
            conn, &sid, &req.from_name, &req.to_name, &req.kind, &req.content, unix_now())?;
        let kb_note = if message.kind == "done" && message.from_name == crew_repo::LEAD {
            let kb = thread_repo::get_thread(conn, &id)?.and_then(|t| t.kanboard_task_id);
            kb.zip(crew_repo::get_latest(conn, &id)?).map(|(task_id, s)| (task_id, format!(
                "Bàn tròn xong: {} ({} ghế, {} tin, ước lượng {:.1}% quota 5h, thread {}).",
                s.session.title, s.members.len(), s.messages.len(), s.session.est_quota_pct, tid
            )))
        } else { None };
        Ok((message, escalated, kb_note))
    }).await?;
    if let Some((task_id, note)) = kb_note { super::crew_merge::spawn_kb_comment(st.config.clone(), task_id, note); }
    Ok(MessageRes { message, escalated })
}

pub(super) async fn do_member(st: &AppState, id: String, name: String, req: MemberReq) -> Result<CrewSnapshot, AppError> {
    st.db.run(move |conn| {
        let sid = session_of(conn, &id, req.session_id)?;
        crew_repo::update_member(conn, &sid, &name, req.patch, unix_now())?;
        snapshot(conn, &id)
    }).await
}

pub async fn propose(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>,
    Json(req): Json<PlanInput>) -> Result<Json<CrewSnapshot>, AppError> {
    do_propose(&st, id, req).await.map(Json)
}

pub async fn approve(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>,
    Json(req): Json<ApproveReq>) -> Result<Json<CrewSnapshot>, AppError> {
    let status = match req.action.as_str() {
        "approve" => "active",
        "cancel" => "cancelled",
        "done" => "done",
        _ => return Err(AppError::BadRequest("action phải là approve, cancel hoặc done.".into())),
    };
    let tid = id.clone();
    let (snap, kb_task) = st.db.run(move |conn| {
        crew_repo::set_status(conn, &id, &req.session_id, status, unix_now())?;
        let kb = thread_repo::get_thread(conn, &id)?.and_then(|t| t.kanboard_task_id);
        Ok((snapshot(conn, &id)?, kb))
    }).await?;
    if status == "done" {
        if let Some(task_id) = kb_task {
            let note = format!(
                "Bàn tròn xong: {} ({} ghế, {} tin, ước lượng {:.1}% quota 5h, thread {}).",
                snap.session.title, snap.members.len(), snap.messages.len(), snap.session.est_quota_pct, tid
            );
            super::crew_merge::spawn_kb_comment(st.config.clone(), task_id, note);
        }
    }
    Ok(Json(snap))
}

pub async fn post_message(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>,
    Json(req): Json<MessageReq>) -> Result<Json<MessageRes>, AppError> {
    do_message(&st, id, req).await.map(Json)
}

pub async fn update_member(State(st): State<AppState>, AuthSession(_): AuthSession,
    Path((id, name)): Path<(String, String)>, Json(req): Json<MemberReq>) -> Result<Json<CrewSnapshot>, AppError> {
    do_member(&st, id, name, req).await.map(Json)
}
