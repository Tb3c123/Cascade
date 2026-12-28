//! `POST /api/plugins/:id/mcp/:server` (duyệt, bật/tắt, nhập giá trị) và `.../test` (chỉ khi đã duyệt).

use super::mcp::{mcp_id, McpState, CLIS};
use super::{mcp_build, mcp_def, store};
use crate::auth::middleware::AuthSession;
use crate::config::AppConfig;
use crate::error::AppError;
use crate::mcp::{custom::KEEP, env_enc, probe};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Deserialize)]
pub struct ApproveReq {
    enabled: bool,
    clis: Vec<String>,
    approve_hash: String,
    #[serde(default)]
    inputs: HashMap<String, String>,
}

fn bad(msg: impl Into<String>) -> AppError { AppError::BadRequest(msg.into()) }
fn missing() -> AppError { AppError::NotFound("Plugin không có MCP này.".into()) }

fn clean_clis(clis: &[String]) -> Result<Vec<String>, AppError> {
    if clis.iter().any(|c| c == "agy") { return Err(bad("MCP trong plugin chưa hỗ trợ agy ở phiên bản 0.39.0")); }
    if let Some(x) = clis.iter().find(|c| !CLIS.contains(&c.as_str())) { return Err(bad(format!("CLI không hợp lệ: {x}"))); }
    Ok(CLIS.iter().filter(|c| clis.iter().any(|x| x == *c)).map(|c| c.to_string()).collect())
}

fn apply(cfg: &AppConfig, id: &str, server: &str, p: &mut store::Plugin, req: ApproveReq) -> Result<(), AppError> {
    let clis = clean_clis(&req.clis)?;
    let preview = p.manifest.mcp.iter().find(|m| m.name == server).ok_or_else(missing)?;
    let d = mcp_def::load(cfg, id, &p.sha, preview);
    let matches = d.hash.as_deref() == Some(req.approve_hash.as_str());
    if req.enabled && !matches {
        return Err(AppError::Conflict("Định nghĩa MCP đã thay đổi. Hãy xem lại rồi duyệt lại.".into()));
    }
    if req.enabled { if let Some(r) = &d.reason { return Err(bad(r.clone())); } }
    let s: &mut McpState = p.mcp_states.entry(server.to_string()).or_default();
    for (k, v) in req.inputs {
        if !d.required.contains(&k) { return Err(bad(format!("MCP không dùng biến {k}."))); }
        if v == KEEP { continue; }
        // `${` sẽ bị claude đọc từ env máy chủ.
        if v.len() > 2000 || v.contains("${") || v.chars().any(char::is_control) { return Err(bad(format!("Giá trị {k} không hợp lệ."))); }
        if v.is_empty() { s.inputs.remove(&k); } else { s.inputs.insert(k, env_enc::seal(cfg, &v)?); }
    }
    s.inputs.retain(|k, _| d.required.contains(k));
    if req.enabled {
        let set = s.open(cfg);
        if let Some(k) = d.required.iter().find(|k| !set.contains_key(*k)) { return Err(bad(format!("Cần nhập giá trị cho {k}."))); }
    }
    if matches { (s.approved_hash, s.needs_reapprove) = (d.hash.clone(), false); }
    (s.enabled, s.clis) = (req.enabled, clis);
    Ok(())
}

pub async fn approve(
    State(st): State<AppState>, AuthSession(_): AuthSession, Path((id, server)): Path<(String, String)>, Json(req): Json<ApproveReq>,
) -> Result<Json<Value>, AppError> {
    store::modify(&st.config, |all| {
        let p = all.plugins.get_mut(&id).ok_or_else(missing)?;
        apply(&st.config, &id, &server, p, req)
    })?;
    super::routes::all(&st.config)
}

pub async fn test(
    State(st): State<AppState>, AuthSession(_): AuthSession, Path((id, server)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    let cfg = &st.config;
    let mut p = store::load_strict(cfg)?.plugins.remove(&id).ok_or_else(missing)?;
    let preview = p.manifest.mcp.iter().find(|m| m.name == server).ok_or_else(missing)?;
    let d = mcp_def::load(cfg, &id, &p.sha, preview);
    let s = p.mcp_states.remove(&server).unwrap_or_default();
    if !s.approved(&d) { return Err(AppError::Conflict("MCP chưa được duyệt ở phiên bản hiện tại.".into())); }
    let inputs = s.open(cfg);
    let mut result = match mcp_build::build(&d, &mcp_id(&id, &server), &server, &inputs) {
        Ok(a) => probe::measure(&a).await,
        Err(e) => probe::fail(e),
    };
    // Giá trị nhập có thể nằm trong chuỗi ghép (`Bearer ${X}`) nên che thêm từng giá trị gốc.
    result.error = result.error.map(|e| inputs.values().filter(|v| v.len() >= 6).fold(e, |e, v| e.replace(v.as_str(), "***")));
    Ok(Json(json!(result)))
}
