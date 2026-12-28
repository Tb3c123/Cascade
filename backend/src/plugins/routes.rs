//! `/api/plugins`: xem trước, cài, cập nhật, bật/tắt, gỡ và đọc skill của plugin.

use super::{install, mcp, mcp_api, repo_url, skills, staging, store};
use crate::auth::middleware::AuthSession;
use crate::config::AppConfig;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;

type Reply = Result<Json<Value>, AppError>;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/plugins", get(list))
        .route("/api/plugins/preview", post(preview))
        .route("/api/plugins/install", post(add))
        .route("/api/plugins/:id", patch(change).delete(remove))
        .route("/api/plugins/:id/update/preview", post(update_preview))
        .route("/api/plugins/:id/update", post(update))
        .route("/api/plugins/:id/skills/:name", get(read_skill))
        .route("/api/plugins/:id/mcp/:server", post(mcp_api::approve))
        .route("/api/plugins/:id/mcp/:server/test", post(mcp_api::test))
}

pub(super) fn all(cfg: &AppConfig) -> Reply {
    let items: Vec<Value> = store::load_strict(cfg)?.plugins.into_iter().map(|(id, p)| {
        let mut v = json!(p);
        v["mcp_states"] = json!(mcp::states(cfg, &id, &p));
        v["id"] = id.into();
        v
    }).collect();
    Ok(Json(json!({ "plugins": items })))
}

fn find(cfg: &AppConfig, id: &str) -> Result<store::Plugin, AppError> {
    store::load_strict(cfg)?.plugins.remove(id).ok_or_else(|| AppError::NotFound(format!("Không có plugin '{id}'.")))
}

/// Chạy trong task riêng: khách ngắt kết nối thì git vẫn được chờ và dọn.
async fn fetch(cfg: AppConfig, url: &str) -> Result<(String, staging::Staging, super::Manifest), AppError> {
    let repo = repo_url::parse(url)?;
    tokio::spawn(async move { staging::create(&cfg, &repo, &repo.url, "https").await })
        .await.map_err(|e| AppError::Internal(e.to_string()))?
}

fn view(cfg: &AppConfig, id: String, meta: &staging::Staging, m: &super::Manifest, skip: Option<&str>) -> Value {
    let mut v = json!(m);
    v["staging_id"] = id.into();
    v["plugin_id"] = meta.plugin_id.clone().into();
    v["url"] = meta.url.clone().into();
    v["sha"] = meta.sha.clone().into();
    v["conflicts"] = json!(skills::conflicts(cfg, &meta.plugin_id, m, skip));
    v
}

async fn list(State(st): State<AppState>, AuthSession(_): AuthSession) -> Reply { all(&st.config) }

#[derive(Deserialize)]
struct PreviewReq { url: String }

async fn preview(State(st): State<AppState>, AuthSession(_): AuthSession, Json(req): Json<PreviewReq>) -> Reply {
    let (id, meta, m) = fetch((*st.config).clone(), &req.url).await?;
    Ok(Json(view(&st.config, id, &meta, &m, None)))
}

#[derive(Deserialize)]
struct InstallReq { staging_id: String, clis: Option<Vec<String>>, #[serde(default)] slugs: HashMap<String, String> }

async fn add(State(st): State<AppState>, AuthSession(_): AuthSession, Json(req): Json<InstallReq>) -> Reply {
    install::install(&st.config, &req.staging_id, req.clis.as_deref(), &req.slugs)?;
    all(&st.config)
}

async fn update_preview(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>) -> Reply {
    let old = find(&st.config, &id)?;
    let (sid, meta, mut m) = fetch((*st.config).clone(), &old.url).await?;
    install::keep_slugs(&st.config, &id, &old.manifest, &mut m);
    let mut v = view(&st.config, sid, &meta, &m, Some(&id));
    v["old_sha"] = old.sha.clone().into();
    v["new_sha"] = meta.sha.clone().into();
    v["changed"] = (old.sha != meta.sha).into();
    v["diff"] = json!(install::diff(&old.manifest, &m));
    Ok(Json(v))
}

#[derive(Deserialize)]
struct UpdateReq { staging_id: String }

async fn update(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>, Json(req): Json<UpdateReq>) -> Reply {
    install::update(&st.config, &id, &req.staging_id)?;
    all(&st.config)
}

#[derive(Deserialize)]
struct PatchReq { enabled: Option<bool>, clis: Option<Vec<String>> }

async fn change(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>, Json(req): Json<PatchReq>) -> Reply {
    install::patch(&st.config, &id, req.enabled, req.clis.as_deref())?;
    all(&st.config)
}

async fn remove(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>) -> Reply {
    install::remove(&st.config, &id)?;
    all(&st.config)
}

async fn read_skill(State(st): State<AppState>, AuthSession(_): AuthSession, Path((id, name)): Path<(String, String)>) -> Reply {
    find(&st.config, &id)?;
    let mine: Vec<_> = skills::effective(&st.config).into_iter().filter(|s| s.plugin_id.as_deref() == Some(&id)).collect();
    let s = mine.iter().find(|s| s.slug == name).or_else(|| mine.iter().find(|s| s.name == name));
    let s = s.filter(|s| s.content.is_some()).ok_or_else(|| AppError::NotFound(format!("Plugin không có skill '{name}'.")))?;
    Ok(Json(json!({ "plugin_id": id, "name": s.name, "slug": s.slug, "description": s.description, "content": s.content })))
}
