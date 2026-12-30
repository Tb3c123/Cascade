//! `/api/roles`: danh sách, lưu, xóa và đặt lại vai; `?workspace_id=` để ghi đè theo dự án.

use super::{defaults, list, store, validate, RoleDef, MAX_PROMPT_BYTES};
use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::orchestrator::settings::load_settings;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Map, Value};

type Reply = Result<Json<Value>, AppError>;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/roles", get(index))
        .route("/api/roles/reset", post(reset))
        .route("/api/roles/:id", put(save).delete(remove))
}

#[derive(Deserialize)]
struct Scope { workspace_id: Option<String> }

/// Mã dự án có thật (viết thường); rỗng = toàn cục.
async fn scope(st: &AppState, q: Scope) -> Result<String, AppError> {
    let ws = q.workspace_id.unwrap_or_default();
    if ws.is_empty() { return Ok(ws); }
    crate::workspace::all_projects(st).await?.into_iter().find(|p| p.id.eq_ignore_ascii_case(&ws))
        .map(|p| p.id.to_ascii_lowercase())
        .ok_or_else(|| AppError::NotFound(format!("Không tìm thấy project '{ws}'.")))
}

async fn items(st: &AppState, ws: &str) -> Result<Vec<super::RoleItem>, AppError> {
    let settings = st.db.run(load_settings).await?;
    Ok(list(&st.config, ws, &settings.role_routes))
}

async fn done(st: &AppState, ws: &str) -> Reply { Ok(Json(json!({ "ok": true, "items": items(st, ws).await? }))) }

async fn index(State(st): State<AppState>, AuthSession(_): AuthSession, Query(mut q): Query<Scope>) -> Reply {
    q.workspace_id = q.workspace_id.filter(|w| !matches!(w.as_str(), "sandbox" | "__root__"));
    let ws = scope(&st, q).await?;
    let items = items(&st, &ws).await?;
    let workspace_id = (!ws.is_empty()).then_some(ws);
    Ok(Json(json!({ "workspace_id": workspace_id, "max_prompt_bytes": MAX_PROMPT_BYTES, "items": items })))
}

/// Trường gửi lên đè lên bản đang có hiệu lực; trường bỏ trống giữ nguyên.
fn merge(base: RoleDef, patch: Map<String, Value>) -> Result<RoleDef, AppError> {
    let mut value = serde_json::to_value(base).map_err(|e| AppError::Internal(e.to_string()))?;
    if let Some(obj) = value.as_object_mut() {
        obj.extend(patch.into_iter().filter(|(_, v)| !v.is_null()));
    }
    serde_json::from_value(value).map_err(|_| AppError::BadRequest("Dữ liệu vai sai kiểu.".into()))
}

async fn save(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>,
    Query(q): Query<Scope>, Json(patch): Json<Map<String, Value>>) -> Reply {
    validate::id(&id)?;
    let ws = scope(&st, q).await?;
    let base = items(&st, &ws).await?.into_iter().find(|r| r.id == id).map(|r| r.def).unwrap_or_default();
    let def = merge(base, patch)?;
    validate::def(&def)?;
    store::modify(&st.config, |s| {
        let map = if ws.is_empty() { &mut s.global } else { s.projects.entry(ws.clone()).or_default() };
        map.insert(id.clone(), def);
        Ok(())
    })?;
    let saved = items(&st, &ws).await?.into_iter().find(|r| r.id == id);
    Ok(Json(json!(saved)))
}

async fn remove(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>, Query(q): Query<Scope>) -> Reply {
    let ws = scope(&st, q).await?;
    store::modify(&st.config, |s| {
        let found = if !ws.is_empty() {
            s.projects.get_mut(&ws).is_some_and(|m| m.remove(&id).is_some())
        } else if defaults::is_builtin(&id) {
            s.global.remove(&id);
            true
        } else {
            let mut found = s.global.remove(&id).is_some();
            for m in s.projects.values_mut() { found |= m.remove(&id).is_some(); }
            found
        };
        if found || defaults::is_builtin(&id) { Ok(()) } else {
            Err(AppError::NotFound(format!("Không có vai '{id}' để xóa.")))
        }
    })?;
    done(&st, &ws).await
}

async fn reset(State(st): State<AppState>, AuthSession(_): AuthSession, Query(q): Query<Scope>) -> Reply {
    let ws = scope(&st, q).await?;
    store::modify(&st.config, |s| {
        if !ws.is_empty() {
            s.projects.remove(&ws);
            return Ok(());
        }
        // Vai tự tạo bị xóa thì ghi đè dự án của nó cũng đi theo.
        let gone = std::mem::take(&mut s.global);
        for m in s.projects.values_mut() { m.retain(|id, _| defaults::is_builtin(id) || !gone.contains_key(id)); }
        Ok(())
    })?;
    done(&st, &ws).await
}
