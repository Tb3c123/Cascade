//! `GET /api/mcp/projects/:ws_id`, `PUT /api/mcp/projects/:ws_id/:mcp_id` (`inherit` | `enable` | `disable`).

use super::project;
use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::routing::{get, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

type Reply = Result<Json<Value>, AppError>;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/mcp/projects/:ws_id", get(list))
        .route("/api/mcp/projects/:ws_id/:mcp_id", put(change))
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode { Inherit, Enable, Disable }

#[derive(Deserialize)]
struct Change { mode: Mode }

/// Mã dự án có thật, viết thường; tránh ghi rác vào `mcp.json`.
async fn known(st: &AppState, ws_id: &str) -> Result<String, AppError> {
    crate::workspace::all_projects(st).await?.into_iter().find(|p| p.id.eq_ignore_ascii_case(ws_id))
        .map(|p| p.id.to_ascii_lowercase())
        .ok_or_else(|| AppError::NotFound(format!("Không tìm thấy project '{ws_id}'.")))
}

fn view(st: &AppState, ws: &str) -> Json<Value> {
    Json(json!({ "workspace_id": ws, "agy_note": project::AGY_NOTE, "items": project::items(&st.config, ws) }))
}

async fn list(State(st): State<AppState>, AuthSession(_): AuthSession, Path(ws_id): Path<String>) -> Reply {
    let ws = known(&st, &ws_id).await?;
    Ok(view(&st, &ws))
}

async fn change(State(st): State<AppState>, AuthSession(_): AuthSession, Path((ws_id, mcp_id)): Path<(String, String)>,
    Json(req): Json<Change>) -> Reply {
    let ws = known(&st, &ws_id).await?;
    let mode = match req.mode {
        Mode::Inherit => None,
        Mode::Enable => Some(true),
        Mode::Disable => Some(false),
    };
    project::set(&st.config, &ws, &mcp_id, mode)?;
    Ok(view(&st, &ws))
}
