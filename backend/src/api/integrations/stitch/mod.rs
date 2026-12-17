//! Google Stitch MCP HTTP proxy & local DESIGN.md/.stitch workspace scanner.
mod autolink;
use crate::auth::middleware::AuthSession;
use crate::config::AppConfig;
use crate::error::AppError;
use crate::state::AppState;
use crate::workspace::discovery::discover_projects;
use axum::extract::{Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{env, fs, path::{Path, PathBuf}, process::Stdio, time::Duration};
use tokio::{io::AsyncWriteExt, process::Command};

#[derive(Deserialize)]
pub struct StitchCfgReq { pub api_key: String }
#[derive(Deserialize)]
pub struct WsQuery { pub workspace_id: Option<String> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StitchLink { pub stitch_project_id: String, #[serde(default)] pub stitch_url: String }
#[derive(Deserialize)]
pub struct LinkReq { pub workspace_id: String, pub stitch_project_id: String, #[serde(default)] pub stitch_url: String }
pub fn load_stitch_key(config: &AppConfig) -> String {
    if let Ok(v) = env::var("STITCH_API_KEY") {
        if !v.trim().is_empty() { return v.trim().to_string(); }
    }
    let p = config.data_dir.join("stitch_config.json");
    fs::read_to_string(p).ok().and_then(|r| serde_json::from_str::<Value>(&r).ok())
        .and_then(|v| v.get("api_key").and_then(Value::as_str).map(|s| s.trim().to_string())).unwrap_or_default()
}
pub fn load_stitch_link(config: &AppConfig, ws_id: Option<&str>) -> Option<StitchLink> {
    let ws = ws_id.filter(|s| !s.is_empty() && !s.contains('/') && !s.contains(".."))?;
    let p = config.data_dir.join("workspaces").join(ws).join("stitch.json");
    fs::read_to_string(p).ok().and_then(|r| serde_json::from_str(&r).ok())
}

pub fn resolve_ws_dir(config: &AppConfig, ws_id: Option<&str>) -> PathBuf {
    let Some(id) = ws_id.filter(|s| !s.is_empty() && *s != "__root__") else { return config.workspace_root.clone(); };
    discover_projects(&config.workspace_root).unwrap_or_default().into_iter().find(|w| w.id == id).map(|w| w.dir).unwrap_or_else(|| config.workspace_root.clone())
}

pub async fn get_config(State(st): State<AppState>, AuthSession(_): AuthSession) -> Json<Value> {
    let key = load_stitch_key(&st.config);
    let masked = if key.len() > 8 { format!("{}...{}", &key[..4], &key[key.len()-4..]) } else if !key.is_empty() { "****".into() } else { String::new() };
    Json(json!({ "configured": !key.is_empty(), "masked": masked }))
}

pub async fn put_config(State(st): State<AppState>, AuthSession(_): AuthSession, Json(req): Json<StitchCfgReq>) -> Result<Json<Value>, AppError> {
    fs::create_dir_all(&st.config.data_dir).map_err(|e| AppError::Internal(e.to_string()))?;
    let p = st.config.data_dir.join("stitch_config.json");
    fs::write(&p, json!({ "api_key": req.api_key.trim() }).to_string()).map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(Json(json!({ "ok": true, "configured": !req.api_key.trim().is_empty() })))
}

pub async fn put_link(State(st): State<AppState>, AuthSession(_): AuthSession, Json(req): Json<LinkReq>) -> Result<Json<Value>, AppError> {
    if req.workspace_id.is_empty() || req.workspace_id.contains('/') || req.workspace_id.contains("..") {
        return Err(AppError::BadRequest("workspace_id không hợp lệ".into()));
    }
    let dir = st.config.data_dir.join("workspaces").join(&req.workspace_id);
    fs::create_dir_all(&dir).map_err(|e| AppError::Internal(e.to_string()))?;
    let link = StitchLink { stitch_project_id: req.stitch_project_id.trim().into(), stitch_url: req.stitch_url.trim().into() };
    fs::write(dir.join("stitch.json"), serde_json::to_string(&link).unwrap_or_default()).map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(Json(json!({ "ok": true, "link": link })))
}

pub async fn list_projects(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    let key = load_stitch_key(&st.config);
    if key.is_empty() { return Ok(Json(json!({ "configured": false, "projects": [] }))); }
    let res = call_stitch_mcp(&key, "list_projects", json!({})).await?;
    Ok(Json(json!({ "configured": true, "projects": res })))
}

pub async fn list_screens(State(st): State<AppState>, AuthSession(_): AuthSession, Query(q): Query<WsQuery>) -> Result<Json<Value>, AppError> {
    let dir = resolve_ws_dir(&st.config, q.workspace_id.as_deref());
    let (design_md, local_screens) = (fs::read_to_string(dir.join("DESIGN.md")).ok(), scan_local_designs(&dir));
    let mut link = load_stitch_link(&st.config, q.workspace_id.as_deref());
    let key = load_stitch_key(&st.config);
    let mut remote = Value::Array(vec![]);
    let mut remote_error = None;
    if link.is_none() && !key.is_empty() {
        if let Some((l, v)) = autolink::try_autolink(&st, q.workspace_id.as_deref(), &key).await { link = Some(l); remote = v; }
    }
    if !key.is_empty() && remote.as_array().is_some_and(Vec::is_empty) {
        if let Some(l) = &link {
            if !l.stitch_project_id.is_empty() {
                match call_stitch_mcp(&key, "list_screens", json!({ "projectId": l.stitch_project_id })).await {
                    Ok(v) => remote = v,
                    Err(e) => remote_error = Some(e.to_string()),
                }
            }
        }
    }
    Ok(Json(json!({
        "configured": !key.is_empty(), "link": link, "design_md": design_md,
        "local_screens": local_screens, "remote_screens": remote, "remote_error": remote_error,
    })))
}

fn scan_local_designs(dir: &Path) -> Vec<Value> {
    let mut out = Vec::new();
    for sub in [".stitch", "docs/design"] {
        let p = dir.join(sub);
        let Ok(rd) = fs::read_dir(&p) else { continue };
        for entry in rd.flatten().take(32) {
            let path = entry.path();
            if !path.is_file() { continue; }
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            let rel = format!("{sub}/{}", entry.file_name().to_string_lossy());
            let name = entry.file_name().to_string_lossy().to_string();
            if ext == "html" || ext == "htm" {
                let html = fs::read_to_string(&path).unwrap_or_default();
                out.push(json!({ "id": rel, "title": name, "kind": "html", "path": rel, "html": html }));
            } else if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "svg") {
                out.push(json!({ "id": rel, "title": name, "kind": "image", "path": rel }));
            }
        }
    }
    out
}

async fn call_stitch_mcp(key: &str, tool: &str, args: Value) -> Result<Value, AppError> {
    let py = r#"import json, sys, urllib.request
p = json.loads(sys.stdin.read())
body = json.dumps({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":p["tool"],"arguments":p["args"]}}).encode()
req = urllib.request.Request("https://stitch.googleapis.com/mcp", data=body, headers={"Content-Type":"application/json","X-Goog-Api-Key":p["key"]}, method="POST")
with urllib.request.urlopen(req, timeout=12) as r:
    raw = r.read().decode("utf-8", "ignore")
for line in raw.splitlines():
    if line.startswith("data: "): line = line[6:]
    if line.strip().startswith("{"):
        d = json.loads(line)
        if "result" in d or "error" in d: print(json.dumps(d)); sys.exit(0)
print(raw)"#;
    let mut cmd = Command::new("python3");
    cmd.args(["-c", py]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| AppError::Internal(e.to_string()))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(json!({"key": key, "tool": tool, "args": args}).to_string().as_bytes()).await;
    }
    let out = tokio::time::timeout(Duration::from_secs(14), child.wait_with_output()).await
        .map_err(|_| AppError::Internal("Stitch MCP timeout".into()))?
        .map_err(|e| AppError::Internal(e.to_string()))?;
    if !out.status.success() {
        return Err(AppError::Internal(String::from_utf8_lossy(&out.stderr).trim().to_string()));
    }
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|e| AppError::Internal(e.to_string()))?;
    if let Some(err) = v.get("error") { return Err(AppError::Internal(err.to_string())); }
    Ok(v.pointer("/result/content/0/text").and_then(Value::as_str)
        .and_then(|s| serde_json::from_str::<Value>(s).ok()).unwrap_or_else(|| v["result"].clone()))
}
