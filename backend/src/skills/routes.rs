//! `/api/skills`: danh sách, đọc theo slug, lưu, bật/tắt, xóa, tải xem trước từ GitHub.

use super::{check, ensure_free, ensure_slug, fetch, store, CLIS};
use crate::auth::{middleware::AuthSession, unix_now};
use crate::config::AppConfig;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

type Reply = Result<Json<Value>, AppError>;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/skills", get(list).post(save))
        .route("/api/skills/settings", post(settings))
        .route("/api/skills/fetch", post(preview))
        .route("/api/skills/:slug", get(read).patch(patch).delete(remove))
}

fn missing(slug: &str) -> AppError { AppError::NotFound(format!("Không có skill '{slug}'.")) }

fn item(cfg: &AppConfig, slug: &str, m: &store::Meta) -> (Value, String) {
    let content = store::read_content(cfg, slug).unwrap_or_default();
    let info = check::inspect(&content);
    let name = if info.name.is_empty() { slug.to_string() } else { info.name };
    let v = json!({ "slug": slug, "name": name, "description": info.description, "clis": m.clis,
        "enabled": m.enabled, "source_url": m.source_url, "updated_at": m.updated_at, "compat": info.compat });
    (v, content)
}

fn all(cfg: &AppConfig) -> Reply {
    let s = store::load_strict(cfg)?;
    let items: Vec<Value> = s.skills.iter().map(|(slug, m)| item(cfg, slug, m).0).collect();
    Ok(Json(json!({ "index_hint": s.index_hint, "items": items })))
}

fn clean_clis(clis: Vec<String>) -> Result<Vec<String>, AppError> {
    if let Some(x) = clis.iter().find(|c| !CLIS.contains(&c.as_str())) {
        return Err(AppError::BadRequest(format!("CLI không hợp lệ: {x}")));
    }
    Ok(CLIS.iter().filter(|c| clis.iter().any(|x| x == *c)).map(|c| c.to_string()).collect())
}

async fn list(State(st): State<AppState>, AuthSession(_): AuthSession) -> Reply { all(&st.config) }

async fn read(State(st): State<AppState>, AuthSession(_): AuthSession, Path(slug): Path<String>) -> Reply {
    ensure_slug(&slug)?;
    let s = store::load_strict(&st.config)?;
    let m = s.skills.get(&slug).ok_or_else(|| missing(&slug))?;
    let (mut v, content) = item(&st.config, &slug, m);
    v["content"] = content.into();
    Ok(Json(v))
}

#[derive(Deserialize)]
struct SaveReq { slug: String, content: String, clis: Option<Vec<String>>, enabled: Option<bool>, source_url: Option<String>, create: Option<bool> }

async fn save(State(st): State<AppState>, AuthSession(_): AuthSession, Json(req): Json<SaveReq>) -> Reply {
    let slug = req.slug;
    ensure_slug(&slug)?;
    ensure_free(&st.config, &slug)?;
    if req.content.trim().is_empty() { return Err(AppError::BadRequest("Nội dung SKILL.md đang trống.".into())); }
    if req.content.len() > check::MAX_BYTES { return Err(AppError::PayloadTooLarge("SKILL.md tối đa 256 KB.".into())); }
    let clis = req.clis.map(clean_clis).transpose()?;
    store::modify(&st.config, |s| {
        let old = s.skills.get(&slug).cloned();
        match (req.create, &old) {
            (Some(true), Some(_)) => return Err(AppError::Conflict(format!("Skill '{slug}' đã tồn tại."))),
            (Some(false), None) => return Err(missing(&slug)),
            _ => {}
        }
        let meta = store::Meta {
            clis: clis.or_else(|| old.as_ref().map(|m| m.clis.clone())).unwrap_or_else(|| CLIS.map(String::from).to_vec()),
            enabled: req.enabled.or_else(|| old.as_ref().map(|m| m.enabled)).unwrap_or(true),
            source_url: req.source_url.or_else(|| old.and_then(|m| m.source_url)).filter(|u| !u.trim().is_empty()),
            updated_at: unix_now(),
        };
        store::write_private(&store::skill_dir(&st.config, &slug).join("SKILL.md"), &req.content)?;
        s.skills.insert(slug.clone(), meta);
        Ok(())
    })?;
    all(&st.config)
}

#[derive(Deserialize)]
struct PatchReq { enabled: Option<bool>, clis: Option<Vec<String>> }

async fn patch(State(st): State<AppState>, AuthSession(_): AuthSession, Path(slug): Path<String>, Json(req): Json<PatchReq>) -> Reply {
    ensure_slug(&slug)?;
    let clis = req.clis.map(clean_clis).transpose()?;
    store::modify(&st.config, |s| {
        let m = s.skills.get_mut(&slug).ok_or_else(|| missing(&slug))?;
        if let Some(on) = req.enabled { m.enabled = on; }
        if let Some(c) = clis { m.clis = c; }
        m.updated_at = unix_now();
        Ok(())
    })?;
    all(&st.config)
}

async fn remove(State(st): State<AppState>, AuthSession(_): AuthSession, Path(slug): Path<String>) -> Reply {
    ensure_slug(&slug)?;
    store::modify(&st.config, |s| {
        s.skills.remove(&slug).ok_or_else(|| missing(&slug))?;
        match std::fs::remove_dir_all(store::skill_dir(&st.config, &slug)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(AppError::Internal(format!("Không xóa được skill: {e}"))),
            _ => Ok(()),
        }
    })?;
    all(&st.config)
}

#[derive(Deserialize)]
struct SettingsReq { index_hint: bool }

async fn settings(State(st): State<AppState>, AuthSession(_): AuthSession, Json(req): Json<SettingsReq>) -> Reply {
    store::modify(&st.config, |s| { s.index_hint = req.index_hint; Ok(()) })?;
    Ok(Json(json!({ "index_hint": req.index_hint })))
}

#[derive(Deserialize)]
struct FetchReq { url: String }

async fn preview(AuthSession(_): AuthSession, Json(req): Json<FetchReq>) -> Reply {
    let content = fetch::fetch(&req.url).await?;
    let info = check::inspect(&content);
    Ok(Json(json!({ "suggested_slug": fetch::suggested_slug(&info.name, req.url.trim()), "content": content,
        "source_url": req.url.trim(), "compat": info.compat })))
}
