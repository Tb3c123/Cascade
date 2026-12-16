//! Kanboard JSON-RPC 2.0 client via `python3 -c` + urllib (Basic auth, 5s timeout).
use crate::config::AppConfig;
use crate::error::AppError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{env, fs, path::PathBuf, process::Stdio, time::Duration};
use tokio::{io::AsyncWriteExt, process::Command};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct KanboardConfig {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub token: String,
}

impl KanboardConfig {
    pub fn load(config: &AppConfig) -> Self {
        let url = env::var("KANBOARD_URL").unwrap_or_default();
        let user = env::var("KANBOARD_API_USER").unwrap_or_default();
        let token = env::var("KANBOARD_API_TOKEN").unwrap_or_default();
        if !token.trim().is_empty() && !url.trim().is_empty() {
            return Self { url, user, token };
        }
        fs::read_to_string(config_path(config)).ok().and_then(|r| serde_json::from_str(&r).ok()).unwrap_or_default()
    }

    pub fn is_configured(&self) -> bool {
        !self.token.trim().is_empty() && !self.url.trim().is_empty()
    }
}

fn config_path(config: &AppConfig) -> PathBuf {
    config.data_dir.join("kanboard.json")
}

pub fn save_config(config: &AppConfig, cfg: &KanboardConfig) -> Result<(), AppError> {
    let raw = serde_json::to_string_pretty(cfg).map_err(|e| AppError::Internal(format!("serialize cfg: {e}")))?;
    fs::write(config_path(config), raw).map_err(|e| AppError::Internal(format!("write kanboard.json: {e}")))
}

const RPC_SCRIPT: &str = r#"
import sys, json, base64, urllib.request
req = json.loads(sys.stdin.buffer.read())
body = json.dumps(req["payload"]).encode("utf-8")
creds = base64.b64encode(f"{req['user']}:{req['token']}".encode("utf-8")).decode("ascii")
h = urllib.request.Request(req["url"], data=body, method="POST", headers={
    "Content-Type": "application/json", "Authorization": f"Basic {creds}"})
try:
    with urllib.request.urlopen(h, timeout=5) as resp:
        sys.stdout.buffer.write(resp.read())
except Exception as e:
    sys.stdout.write(json.dumps({"error": str(e)}))
    sys.exit(1)
"#;

async fn call_rpc(cfg: &KanboardConfig, method: &str, params: Value) -> Result<Value, AppError> {
    if !cfg.is_configured() {
        return Err(AppError::BadRequest("Kanboard chưa được cấu hình.".into()));
    }
    let payload = json!({ "jsonrpc": "2.0", "method": method, "id": 1, "params": params });
    let input = json!({ "url": cfg.url, "user": cfg.user, "token": cfg.token, "payload": payload });
    let input_bytes = serde_json::to_vec(&input).map_err(|e| AppError::Internal(format!("encode rpc: {e}")))?;
    let mut child = Command::new("python3").arg("-c").arg(RPC_SCRIPT)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
        .spawn().map_err(|e| AppError::Internal(format!("spawn python3: {e}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(&input_bytes).await;
    }
    let out = tokio::time::timeout(Duration::from_secs(6), child.wait_with_output()).await
        .map_err(|_| AppError::Internal("Kanboard RPC hết thời gian chờ.".into()))?
        .map_err(|e| AppError::Internal(format!("kanboard rpc: {e}")))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let doc: Value = serde_json::from_str(&text).map_err(|e| AppError::Internal(format!("parse response: {e}")))?;
    if let Some(err) = doc.get("error") {
        return Err(AppError::Internal(format!("Kanboard RPC lỗi: {err}")));
    }
    doc.get("result").cloned().ok_or_else(|| AppError::Internal("Kanboard RPC thiếu result.".into()))
}

pub async fn get_board(config: &AppConfig, project_id: i64) -> Result<Value, AppError> {
    let cfg = KanboardConfig::load(config);
    if !cfg.is_configured() {
        return Ok(json!({ "configured": false, "project_id": project_id, "columns": [], "tasks": [], "error": null }));
    }
    let columns = call_rpc(&cfg, "getColumns", json!({ "project_id": project_id })).await;
    let tasks = call_rpc(&cfg, "getAllTasks", json!({ "project_id": project_id, "status_id": 1 })).await;
    match (columns, tasks) {
        (Ok(cols), Ok(tks)) => Ok(json!({ "configured": true, "project_id": project_id, "columns": cols, "tasks": tks, "error": null })),
        (c, t) => {
            let err = c.err().or_else(|| t.err()).map(|e| e.to_string());
            Ok(json!({ "configured": true, "project_id": project_id, "columns": [], "tasks": [], "error": err }))
        }
    }
}

pub async fn create_task(config: &AppConfig, project_id: i64, title: &str, description: &str, column_id: Option<i64>) -> Result<Value, AppError> {
    let cfg = KanboardConfig::load(config);
    let mut params = json!({ "project_id": project_id, "title": title, "description": description });
    if let Some(cid) = column_id {
        params["column_id"] = json!(cid);
    }
    accepted(call_rpc(&cfg, "createTask", params).await?)
}

pub async fn update_task(config: &AppConfig, task_id: i64, title: Option<&str>, description: Option<&str>) -> Result<Value, AppError> {
    let cfg = KanboardConfig::load(config);
    let mut params = json!({ "id": task_id });
    if let Some(t) = title {
        params["title"] = json!(t);
    }
    if let Some(d) = description {
        params["description"] = json!(d);
    }
    accepted(call_rpc(&cfg, "updateTask", params).await?)
}

/// Kanboard báo thất bại bằng `false` chứ không trả lỗi RPC.
fn accepted(result: Value) -> Result<Value, AppError> {
    if result == Value::Bool(false) {
        return Err(AppError::BadRequest("Kanboard từ chối thao tác.".into()));
    }
    Ok(result)
}

fn as_i64(v: &Value) -> i64 {
    v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0)
}

pub async fn move_task(config: &AppConfig, task_id: i64, column_id: i64) -> Result<Value, AppError> {
    let cfg = KanboardConfig::load(config);
    let task = call_rpc(&cfg, "getTask", json!({ "task_id": task_id })).await?;
    let project_id = task.get("project_id").map(as_i64).unwrap_or(0);
    let swimlane_id = task.get("swimlane_id").map(as_i64).unwrap_or(0);
    let position = task.get("position").map(as_i64).unwrap_or(1);
    let params = json!({ "project_id": project_id, "task_id": task_id, "column_id": column_id, "position": position, "swimlane_id": swimlane_id });
    accepted(call_rpc(&cfg, "moveTaskPosition", params).await?)
}

pub async fn get_comments(config: &AppConfig, task_id: i64) -> Result<Value, AppError> {
    let cfg = KanboardConfig::load(config);
    call_rpc(&cfg, "getAllComments", json!({ "task_id": task_id })).await
}

pub async fn add_comment(config: &AppConfig, task_id: i64, content: &str) -> Result<Value, AppError> {
    let cfg = KanboardConfig::load(config);
    accepted(call_rpc(&cfg, "createComment", json!({ "task_id": task_id, "content": content })).await?)
}
