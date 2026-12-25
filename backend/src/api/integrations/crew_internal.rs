//! `/internal/crew/*` cho MCP tool: cùng logic với REST công khai, xác thực bằng token nội bộ.
use super::crew::{self, MemberReq, MessageReq, MessageRes};
use crate::db::crew_repo::{self, CrewSnapshot, PlanInput};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ProposeReq {
    thread_id: String,
    #[serde(flatten)]
    plan: PlanInput,
}

#[derive(Deserialize)]
pub struct SendReq {
    thread_id: String,
    #[serde(flatten)]
    message: MessageReq,
}

#[derive(Deserialize)]
pub struct SeatReq {
    thread_id: String,
    name: String,
    #[serde(flatten)]
    member: MemberReq,
}

#[derive(Deserialize)]
pub struct StatusReq {
    thread_id: String,
}

pub(super) fn check(st: &AppState, headers: &HeaderMap) -> Result<(), AppError> {
    let tok = headers.get("x-internal-token").and_then(|v| v.to_str().ok()).unwrap_or("");
    if tok != st.internal_token {
        return Err(AppError::Unauthorized("Invalid internal token".into()));
    }
    Ok(())
}

pub async fn propose(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<ProposeReq>)
    -> Result<Json<CrewSnapshot>, AppError> {
    check(&st, &headers)?;
    crew::do_propose(&st, req.thread_id, req.plan).await.map(Json)
}

pub async fn send(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<SendReq>)
    -> Result<Json<MessageRes>, AppError> {
    check(&st, &headers)?;
    crew::do_message(&st, req.thread_id, req.message).await.map(Json)
}

pub async fn member(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<SeatReq>)
    -> Result<Json<CrewSnapshot>, AppError> {
    check(&st, &headers)?;
    crew::do_member(&st, req.thread_id, req.name, req.member).await.map(Json)
}

pub async fn status(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<StatusReq>)
    -> Result<Json<Option<CrewSnapshot>>, AppError> {
    check(&st, &headers)?;
    st.db.run(move |conn| {
        crew::require_thread(conn, &req.thread_id)?;
        crew_repo::get_latest(conn, &req.thread_id)
    }).await.map(Json)
}
