//! `GET /api/mcp`, `POST /api/mcp/:id` (bật/tắt, chọn CLI, khóa cho preset lẫn tùy chỉnh), `POST /api/mcp/:id/test`,
//! `POST /api/mcp/custom` (tạo/sửa MCP tùy chỉnh), `DELETE /api/mcp/custom/:id`.

use super::custom::{self, CustomIn, KEEP};
use super::{available, entry_of, load, presets::PRESETS, probe, update, Update};
use crate::auth::middleware::AuthSession;
use crate::config::AppConfig;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::Json;
use serde_json::{json, Value};

/// Không bao giờ trả khóa hay giá trị env: chỉ `has_secret`, `hint` và tên biến env (giá trị thay bằng `KEEP`).
fn custom_view(s: &super::Stored) -> Vec<Value> {
    s.custom.iter().map(|c| {
        let (d, e) = (&c.def, &c.entry);
        let env: serde_json::Map<String, Value> = d.env.keys().map(|k| (k.clone(), KEEP.into())).collect();
        json!({
            "id": d.id, "name": d.name, "kind": d.kind, "url": d.url, "command": d.command, "args": d.args, "env": env,
            "secret_header": d.secret_header, "secret_prefix": d.secret_prefix, "secret_env": d.secret_env,
            "takes_secret": c.key().is_some(), "has_secret": e.secret.is_some(), "hint": e.hint,
            "enabled": e.enabled, "clis": e.clis,
        })
    }).collect()
}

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
        "custom": custom_view(&s),
        "builtin": [
            { "id": "cascade_context", "name": "Cascade context", "purpose": "Hỏi người dùng, giao việc cho CLI khác, ngữ cảnh workspace", "enabled": true },
            { "id": "stitch", "name": "Stitch", "purpose": "Sinh và sửa màn hình thiết kế (khóa mã hóa, đặt ở tab Kết nối)", "enabled": stitch,
              "hint": super::stitch_key::hint(cfg) },
        ],
    })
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
    let mut out = view(cfg);
    out["warnings"] = json!(warnings);
    Json(out)
}

pub async fn get_mcp(State(st): State<AppState>, AuthSession(_): AuthSession) -> Json<Value> {
    let mut out = view(&st.config);
    out["external"] = json!(super::external::scan(&st.config).await);
    let mut warnings = super::attach::codex_usable(&st.config).1;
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
    update(&st.config, &id, u)?;
    Ok(respond(&st.config, true).await)
}

pub async fn post_custom(State(st): State<AppState>, AuthSession(_): AuthSession, Json(inp): Json<CustomIn>) -> Result<Json<Value>, AppError> {
    let id = inp.def.id.trim().to_string();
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
