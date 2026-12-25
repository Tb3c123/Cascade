//! REST quản lý lịch chạy (`/api/schedules`) và route nội bộ cho MCP `schedule_*` (`/internal/schedules/*`).
use super::crew_internal::check;
use crate::auth::middleware::AuthSession;
use crate::db::thread_repo;
use crate::error::AppError;
use crate::scheduler::models::SchedulePatch;
use crate::scheduler::{repo, service, worker};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

type Reply = Result<Json<Value>, AppError>;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/schedules", get(list).post(create))
        .route("/api/schedules/:id", patch(update).delete(remove))
        .route("/api/schedules/:id/run", post(run_now))
        .route("/api/schedules/:id/runs", get(runs))
        .route("/internal/schedules/create", post(mcp_create))
        .route("/internal/schedules/list", post(mcp_list))
        .route("/internal/schedules/manage", post(mcp_manage))
}

async fn all(st: &AppState) -> Reply {
    let items = st.db.run(repo::list).await?;
    Ok(Json(json!({ "items": items })))
}

async fn delete(st: &AppState, id: String) -> Reply {
    st.db.run(move |conn| repo::delete(conn, &id)).await?;
    Ok(Json(json!({ "ok": true })))
}

async fn list(State(st): State<AppState>, AuthSession(_): AuthSession) -> Reply {
    all(&st).await
}

async fn create(State(st): State<AppState>, AuthSession(_): AuthSession, Json(req): Json<SchedulePatch>)
    -> Result<(StatusCode, Json<Value>), AppError> {
    let item = service::create(&st, req).await?;
    Ok((StatusCode::CREATED, Json(json!({ "item": item }))))
}

async fn update(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>, Json(req): Json<SchedulePatch>) -> Reply {
    let item = service::update(&st, id, req).await?;
    Ok(Json(json!({ "item": item })))
}

async fn remove(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>) -> Reply {
    delete(&st, id).await
}

async fn run_now(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>) -> Reply {
    let thread_id = worker::execute_schedule(st, id).await?;
    Ok(Json(json!({ "ok": true, "thread_id": thread_id })))
}

async fn runs(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>) -> Reply {
    let items = st.db.run(move |conn| {
        repo::require(conn, &id)?;
        repo::list_runs(conn, &id, repo::KEEP_RUNS)
    }).await?;
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
struct McpCreateReq {
    /// Chat đang gọi tool: cho biết dự án, chat cố định mặc định và trần quyền của lịch.
    caller_thread_id: Option<String>,
    #[serde(flatten)]
    schedule: SchedulePatch,
}

#[derive(Deserialize)]
struct ManageReq {
    id: String,
    action: String,
}

fn mode_rank(mode: &str) -> u8 {
    match mode { "plan" => 0, "edit" => 1, "auto" => 2, _ => 3 }
}

async fn mcp_create(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<McpCreateReq>) -> Reply {
    check(&st, &headers)?;
    let mut p = req.schedule;
    // Lượt của Agent dùng chế độ riêng của Agent, vượt được trần quyền bên dưới: MCP không được gắn phòng.
    (p.room_id, p.agent_id) = (None, None);
    if let Some(caller) = req.caller_thread_id {
        let thread = st.db.run(move |conn| thread_repo::get_thread(conn, &caller)).await?
            .ok_or_else(|| AppError::NotFound("Không tìm thấy chat đang gọi.".into()))?;
        // Chat ở chế độ Plan không được tự đặt lịch chạy với quyền cao hơn chính nó.
        let wanted = p.execution_mode.take().unwrap_or_else(|| thread.execution_mode.clone());
        let over = mode_rank(&wanted) > mode_rank(&thread.execution_mode);
        p.execution_mode = Some(if over { thread.execution_mode } else { wanted });
        if p.thread_mode.as_deref() == Some("reuse") && p.workspace_id.is_none() && p.thread_id.is_none() {
            p.thread_id = Some(Some(thread.id));
        }
        if p.workspace_id.is_none() { p.workspace_id = Some(thread.workspace_id); }
    }
    let item = service::create(&st, p).await?;
    Ok(Json(json!({ "item": item })))
}

async fn mcp_list(State(st): State<AppState>, headers: HeaderMap) -> Reply {
    check(&st, &headers)?;
    all(&st).await
}

async fn mcp_manage(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<ManageReq>) -> Reply {
    check(&st, &headers)?;
    let enabled = match req.action.as_str() {
        "enable" => true,
        "disable" => false,
        "delete" => return delete(&st, req.id).await,
        _ => return Err(AppError::BadRequest("action phải là enable, disable hoặc delete.".into())),
    };
    let item = service::update(&st, req.id, SchedulePatch { enabled: Some(enabled), ..Default::default() }).await?;
    Ok(Json(json!({ "item": item })))
}
