//! Kanboard board/task/comment HTTP endpoints backed by JSON-RPC via python3.
use crate::auth::middleware::AuthSession;
use crate::db::{cli_session_repo, thread_repo};
use crate::error::AppError;
use crate::factory;
use crate::state::AppState;
use crate::workspace::kanboard::{self, KanboardConfig};
use axum::extract::{Path, Query, State};
use axum::Json;
use serde::Deserialize;
use rusqlite::Connection;
use serde_json::{json, Map, Value};

#[derive(Debug, Deserialize)]
pub struct BoardQuery {
    pub project_id: i64,
}

pub async fn get_tasks(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Query(q): Query<BoardQuery>,
) -> Result<Json<Value>, AppError> {
    let mut board = kanboard::get_board(&st.config, q.project_id).await?;
    let (threads, factories) = st.db.run(move |conn| {
        Ok((linked_threads(conn, q.project_id)?, factory::summary::latest_by_task(conn, q.project_id)?))
    }).await?;
    board["linked_threads"] = threads;
    board["factory_summaries"] = factories;
    Ok(Json(board))
}

/// Map `task_id` (chuỗi) sang các chat đã gắn với thẻ đó.
fn linked_threads(conn: &Connection, project_id: i64) -> Result<Value, AppError> {
    let running = cli_session_repo::active_run_thread_ids(conn)?;
    let mut map = Map::new();
    for t in thread_repo::list_by_kanboard_project(conn, project_id)? {
        let Some(task_id) = t.kanboard_task_id else { continue };
        let item = json!({
            "id": t.id, "title": t.title, "preferred_cli": t.preferred_cli,
            "updated_at": t.updated_at, "has_active_run": running.contains(&t.id),
        });
        if let Value::Array(items) = map.entry(task_id.to_string()).or_insert_with(|| json!([])) {
            items.push(item);
        }
    }
    Ok(Value::Object(map))
}

#[derive(Debug, Deserialize)]
pub struct CreateTaskReq {
    pub project_id: i64,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub column_id: Option<i64>,
}

pub async fn create_task(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Json(req): Json<CreateTaskReq>,
) -> Result<Json<Value>, AppError> {
    let result = kanboard::create_task(&st.config, req.project_id, &req.title, &req.description, req.column_id).await?;
    Ok(Json(result))
}

#[derive(Debug, Deserialize)]
pub struct UpdateTaskReq {
    pub title: Option<String>,
    pub description: Option<String>,
    pub column_id: Option<i64>,
}

pub async fn update_task(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<i64>,
    Json(req): Json<UpdateTaskReq>,
) -> Result<Json<Value>, AppError> {
    if req.title.is_some() || req.description.is_some() {
        kanboard::update_task(&st.config, id, req.title.as_deref(), req.description.as_deref()).await?;
    }
    if let Some(cid) = req.column_id {
        kanboard::move_task(&st.config, id, cid).await?;
    }
    Ok(Json(json!({ "ok": true })))
}

pub async fn get_comments(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<i64>,
) -> Result<Json<Value>, AppError> {
    let items = kanboard::get_comments(&st.config, id).await?;
    Ok(Json(json!({ "items": items })))
}

#[derive(Debug, Deserialize)]
pub struct AddCommentReq {
    pub content: String,
}

pub async fn add_comment(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<i64>,
    Json(req): Json<AddCommentReq>,
) -> Result<Json<Value>, AppError> {
    let result = kanboard::add_comment(&st.config, id, &req.content).await?;
    Ok(Json(result))
}

pub async fn get_config(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
) -> Json<Value> {
    let cfg = KanboardConfig::load(&st.config);
    Json(json!({
        "configured": cfg.is_configured(),
        "url": cfg.url,
        "user": cfg.user,
    }))
}

pub async fn put_config(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Json(cfg): Json<KanboardConfig>,
) -> Result<Json<Value>, AppError> {
    let prev = KanboardConfig::load(&st.config);
    // Không gửi token cũ sang một máy chủ khác.
    if cfg.token.trim().is_empty() && cfg.url.trim() != prev.url.trim() && !prev.token.is_empty() {
        return Err(AppError::BadRequest("Đổi địa chỉ Kanboard thì cần nhập lại token.".into()));
    }
    let next = KanboardConfig {
        url: cfg.url,
        user: cfg.user,
        token: if cfg.token.trim().is_empty() { prev.token } else { cfg.token },
    };
    kanboard::save_config(&st.config, &next)?;
    Ok(Json(json!({ "ok": true })))
}
