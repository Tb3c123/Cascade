//! `GET /api/mcp`, `POST /api/mcp/:id` (bật/tắt, chọn CLI, khóa cho preset lẫn tùy chỉnh), `POST /api/mcp/:id/test`,
//! `POST /api/mcp/custom` (tạo/sửa MCP tùy chỉnh), `DELETE /api/mcp/custom/:id`,
//! `POST /api/mcp/import/preview|apply` (nhập JSON `mcpServers`).

use super::custom::{self, CustomIn};
use super::import::{self, ApplyIn, PreviewIn};
use super::{agy_guard, env_enc, load, probe, update, Update};
pub use super::view::view;
use crate::auth::middleware::AuthSession;
use crate::config::AppConfig;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde_json::{json, Value};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/mcp", get(get_mcp))
        .route("/api/mcp/custom", post(post_custom))
        .route("/api/mcp/custom/:id", delete(delete_custom))
        .route("/api/mcp/:id", post(post_mcp))
        .route("/api/mcp/:id/test", post(post_test))
        .route("/api/mcp/import/preview", post(post_preview))
        .route("/api/mcp/import/apply", post(post_apply))
        .merge(super::project_routes::routes())
}

/// Server `id` có đang (hoặc sẽ) nằm trong cấu hình agy không.
fn touches_agy(cfg: &AppConfig, id: &str) -> bool {
    let s = load(cfg);
    s.agy_synced.iter().any(|x| x == id) || super::active(cfg, "agy").iter().any(|a| a.id == id)
}

/// Đồng bộ agy (nếu cần) rồi trả danh mục kèm cảnh báo.
async fn respond(cfg: &AppConfig, sync: bool) -> Json<Value> {
    let mut warnings = Vec::new();
    if sync {
        let c = cfg.clone();
        warnings = tokio::task::spawn_blocking(move || super::agy_sync::sync(&c)).await.unwrap_or_default();
    }
    warnings.extend(super::attach::codex_usable(cfg).1);
    warnings.extend(env_enc::warnings(cfg, &load(cfg)));
    let mut out = view(cfg);
    out["warnings"] = json!(warnings);
    Json(out)
}

pub async fn get_mcp(State(st): State<AppState>, AuthSession(_): AuthSession) -> Json<Value> {
    let mut out = view(&st.config);
    out["external"] = json!(super::external::scan(&st.config).await);
    let mut warnings = super::attach::codex_usable(&st.config).1;
    warnings.extend(env_enc::warnings(&st.config, &load(&st.config)));
    warnings.extend(super::load_strict(&st.config).err().map(|e| e.to_string()));
    out["warnings"] = json!(warnings);
    Json(out)
}

pub async fn post_mcp(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
    Json(u): Json<Update>,
) -> Result<Json<Value>, AppError> {
    agy_guard::check_update(&st.config, &id, &u).await?;
    update(&st.config, &id, u)?;
    Ok(respond(&st.config, true).await)
}

pub async fn post_custom(State(st): State<AppState>, AuthSession(_): AuthSession, Json(inp): Json<CustomIn>) -> Result<Json<Value>, AppError> {
    let id = inp.def.id.trim().to_string();
    agy_guard::check_update(&st.config, &id, &inp.update).await?;
    let before = touches_agy(&st.config, &id);
    custom::upsert(&st.config, inp)?;
    let sync = before || touches_agy(&st.config, &id);
    Ok(respond(&st.config, sync).await)
}

pub async fn delete_custom(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>) -> Result<Json<Value>, AppError> {
    let sync = touches_agy(&st.config, &id);
    custom::delete(&st.config, &id)?;
    Ok(respond(&st.config, sync).await)
}

pub async fn post_test(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>) -> Result<Json<Value>, AppError> {
    Ok(Json(json!(probe::test(&st.config, &id).await?)))
}

pub async fn post_preview(State(st): State<AppState>, AuthSession(_): AuthSession, Json(inp): Json<PreviewIn>) -> Result<Json<Value>, AppError> {
    Ok(Json(import::preview(&st.config, &inp.json)?))
}

pub async fn post_apply(State(st): State<AppState>, AuthSession(_): AuthSession, Json(inp): Json<ApplyIn>) -> Result<Json<Value>, AppError> {
    let imported = import::apply(&st.config, inp)?;
    let Json(catalog) = respond(&st.config, false).await;
    Ok(Json(json!({ "imported": imported, "catalog": catalog })))
}
