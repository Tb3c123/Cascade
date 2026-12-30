//! REST công khai của Factory Dock, ghép cùng các route nội bộ.
use super::{db_err, emit, internal, repo, state, FactorySnapshot};
use crate::auth::{middleware::AuthSession, unix_now};
use crate::db::thread_repo;
use crate::error::AppError;
use crate::state::AppState;
use crate::workspace::kanboard_notify::spawn_kb_comment;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct ActionReq {
    session_id: String,
    action: String,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/threads/:id/factory", get(latest))
        .route("/api/threads/:id/factory/steps/:step_id/evidence", get(evidence))
        .route("/api/threads/:id/factory/action", post(action))
        .route("/internal/factory/propose", post(internal::propose))
        .route("/internal/factory/step", post(internal::step))
        .route("/internal/factory/gate", post(internal::gate))
        .route("/internal/factory/status", post(internal::status))
}

async fn latest(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>)
    -> Result<Json<Option<FactorySnapshot>>, AppError> {
    st.db.run(move |conn| repo::get_latest(conn, &id)).await.map(Json)
}

async fn evidence(State(st): State<AppState>, AuthSession(_): AuthSession,
    Path((id, step_id)): Path<(String, String)>) -> Result<Json<Value>, AppError> {
    st.db.run(move |conn| {
        let (summary, raw): (String, Option<String>) = conn.query_row(
            "SELECT p.summary, p.evidence_json FROM crew_steps p JOIN crew_sessions s ON s.id = p.session_id
             WHERE p.id = ?1 AND s.thread_id = ?2 AND s.mode = 'factory'",
            params![step_id, id], |r| Ok((r.get(0)?, r.get(1)?)),
        ).optional().map_err(db_err)?.ok_or_else(|| AppError::NotFound("Không tìm thấy bước Factory.".into()))?;
        let evidence = raw.map(|t| serde_json::from_str::<Value>(&t).unwrap_or(Value::String(t)));
        // Bằng chứng do chính worker khai, server không tự kiểm.
        Ok(json!({ "step_id": step_id, "self_reported": true, "summary": summary, "evidence": evidence }))
    }).await.map(Json)
}

async fn action(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>,
    Json(req): Json<ActionReq>) -> Result<Json<FactorySnapshot>, AppError> {
    let (snap, task) = st.db.run(move |conn| {
        let current = repo::owned(conn, &id, Some(&req.session_id))?;
        state::act(conn, &current, &req.action, unix_now())?;
        let task = thread_repo::get_thread(conn, &id)?.and_then(|t| t.kanboard_task_id);
        Ok((repo::get(conn, &current.session_id)?, task))
    }).await?;
    emit::publish(&st, &snap);
    if let Some(task_id) = task.filter(|_| snap.status == "done") {
        let note = format!("Software Factory đã chốt: {} ({} bước, {} vòng, thread {}).",
            snap.title, snap.steps.len(), snap.round, snap.thread_id);
        spawn_kb_comment(st.config.clone(), task_id, note);
    }
    Ok(Json(snap))
}
