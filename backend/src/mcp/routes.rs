//! `GET /api/mcp`, `POST /api/mcp/:id` (bật/tắt, chọn CLI, khóa), `POST /api/mcp/:id/test`.

use super::{available, entry_of, load, presets::PRESETS, probe, update, Update};
use crate::auth::middleware::AuthSession;
use crate::config::AppConfig;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::Json;
use serde_json::{json, Value};

pub fn view(cfg: &AppConfig) -> Value {
    let s = load(cfg);
    let items: Vec<Value> = PRESETS.iter().map(|p| {
        let e = entry_of(&s, p.id);
        let run = if p.is_http() { p.url.to_string() } else { format!("{} {}", p.command, p.args.join(" ")) };
        json!({
            "id": p.id, "name": p.name, "purpose": p.purpose, "kind": if p.is_http() { "http" } else { "stdio" },
            "run": super::fill(cfg, &run), "needs": p.needs, "license": p.license,
            "secret_label": (p.secret.is_some()).then_some(p.secret_label), "secret_required": p.secret_required,
            "available": available(cfg, p), "enabled": e.enabled, "clis": e.clis, "hint": e.hint,
        })
    }).collect();
    let stitch = !crate::api::integrations::stitch::load_stitch_key(cfg).is_empty();
    json!({
        "items": items,
        "builtin": [
            { "id": "cascade_context", "name": "Cascade context", "purpose": "Hỏi người dùng, giao việc cho CLI khác, ngữ cảnh workspace", "enabled": true },
            { "id": "stitch", "name": "Stitch", "purpose": "Sinh và sửa màn hình thiết kế (khóa mã hóa, đặt ở tab Kết nối)", "enabled": stitch,
              "hint": super::stitch_key::hint(cfg) },
        ],
    })
}

pub async fn get_mcp(State(st): State<AppState>, AuthSession(_): AuthSession) -> Json<Value> {
    Json(view(&st.config))
}

pub async fn post_mcp(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
    Json(u): Json<Update>,
) -> Result<Json<Value>, AppError> {
    update(&st.config, &id, u)?;
    let cfg = st.config.clone();
    let warnings = tokio::task::spawn_blocking(move || super::agy_sync::sync(&cfg)).await.unwrap_or_default();
    let mut out = view(&st.config);
    out["warnings"] = json!(warnings);
    Ok(Json(out))
}

pub async fn post_test(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>) -> Result<Json<Value>, AppError> {
    Ok(Json(json!(probe::test(&st.config, &id).await?)))
}
