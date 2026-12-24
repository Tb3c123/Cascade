//! Internal sub-agent delegation endpoint with live SSE worker streaming.
use super::{delegate_route, delegate_usage, target_dispatch};
use crate::db::worker_repo::find_thread_by_workspace_role;
use crate::error::AppError;
use crate::runner::process::{run_cli_process, StreamSignal};
use crate::runner::stream::RunChannel;
use crate::runner::RunSpec;
use crate::state::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::{mpsc, watch};

static WORKER_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Deserialize)]
pub struct DelegateReq {
    pub cli: String,
    pub role: String,
    pub prompt: String,
    pub model: Option<String>,
    #[serde(default)]
    pub thread_id: String,
    #[serde(default)]
    pub run_id: String,
    #[serde(default)]
    pub message_id: String,
    pub execution_mode: Option<String>,
    pub cwd: Option<String>,
    #[serde(default)]
    pub workspace_id: String,
    pub tier: Option<String>,
    pub task_group: Option<String>,
    #[serde(default)]
    pub dispatch_depth: u32,
}

pub async fn delegate_cli(
    State(st): State<AppState>,
    headers: HeaderMap,
    Json(mut req): Json<DelegateReq>,
) -> Result<Json<Value>, AppError> {
    let tok = headers.get("x-internal-token").and_then(|v| v.to_str().ok()).unwrap_or("");
    if tok != st.internal_token {
        return Err(AppError::Unauthorized("Invalid internal token".into()));
    }
    if req.dispatch_depth >= 1 {
        return Err(AppError::Forbidden("Không cho phép delegate lồng nhau ở phiên dispatch.".into()));
    }
    let worker_id = format!("w-{}", WORKER_SEQ.fetch_add(1, Ordering::Relaxed));
    let ch = (!req.run_id.is_empty()).then(|| st.runs.get(&req.run_id)).flatten();
    let ws_id = derive_ws_id(&req);
    if !ws_id.is_empty() && !req.role.is_empty() {
        let (w, r, t) = (ws_id, req.role.clone(), req.thread_id.clone());
        if let Some(target) = st.db.run(move |conn| find_thread_by_workspace_role(conn, &w, &r, &t)).await? {
            emit_worker(&ch, &req, &worker_id, "started", Some(&req.prompt));
            return target_dispatch::run_in_target_thread(&st, &req, target, &worker_id, &ch).await;
        }
    }
    // Từ đây `req.cli`/`req.model` là giá trị router đã chọn.
    let effort = delegate_route::resolve(&st, &mut req).await?;
    if let Some(c) = &ch {
        c.upsert_worker(json!({"worker_id": worker_id, "cli": req.cli, "role": req.role, "prompt": req.prompt, "model": req.model, "status": "running", "thinking": "", "text": ""}));
    }
    emit_worker(&ch, &req, &worker_id, "started", Some(&req.prompt));

    let cwd = req.cwd.as_deref().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let spec = RunSpec {
        thread_id: req.thread_id.clone(),
        workspace_id: None,
        cli: req.cli.clone(),
        model: req.model.clone().unwrap_or_default(),
        effort,
        execution_mode: req.execution_mode.clone().unwrap_or_else(|| "auto".into()),
        cwd,
        attach_shared_dir: false,
        native_session_id: None,
        thread_title: format!("Worker {}", req.role),
        prompt: req.prompt.clone(),
        ephemeral: true,
        bwrap_ready: st.bwrap_ready,
        dispatch_depth: 1,
        internal_token: String::new(),
        run_id: String::new(),
        message_id: String::new(),
    };
    let (_cancel_tx, cancel_rx) = watch::channel(false);
    let (sig_tx, mut sig_rx) = mpsc::unbounded_channel::<StreamSignal>();
    let ch_fwd = ch.clone();
    let (mid, wid, cli, role, rid) = (req.message_id.clone(), worker_id.clone(), req.cli.clone(), req.role.clone(), req.run_id.clone());
    let fwd = tokio::spawn(async move {
        let (mut think_acc, mut text_acc) = (String::new(), String::new());
        while let Some(sig) = sig_rx.recv().await {
            let (is_think, delta) = match sig {
                StreamSignal::Token(t) => (false, t),
                StreamSignal::Thinking(t) => (true, t),
                StreamSignal::Tool { name, summary, .. } => (true, format!("\n[tool: {name}] {summary}\n")),
                _ => continue,
            };
            if is_think { think_acc.push_str(&delta) } else { text_acc.push_str(&delta) }
            if let Some(c) = &ch_fwd {
                c.append_worker_delta(&wid, is_think, &delta);
                let ph = if is_think { "thinking" } else { "token" };
                c.emit("worker", json!({"message_id": mid, "worker_id": wid, "cli": cli, "role": role, "phase": ph, "text": delta}), &rid);
            }
        }
        (think_acc, text_acc)
    });

    let res = run_cli_process(&st.config, &spec, cancel_rx, sig_tx).await;
    let usage = res.as_ref().ok().and_then(|out| out.usage);
    delegate_usage::record(&st, &req, &worker_id, (&req.cli, req.model.as_deref().unwrap_or("")), None, usage).await;
    let (think_acc, text_acc) = fwd.await.unwrap_or_default();
    let (ok, final_text) = match res {
        Ok(out) if out.fatal.is_none() && out.rate_limited.is_none() => (true, if out.full_text.is_empty() { text_acc } else { out.full_text }),
        Ok(out) => (false, out.fatal.or_else(|| out.rate_limited.map(|(_, r)| r)).unwrap_or_else(|| "Worker error".into())),
        Err(e) => (false, e.to_string()),
    };
    let (phase, status) = if ok { ("done", "done") } else { ("error", "error") };
    let worker_val = json!({"worker_id": worker_id, "cli": req.cli, "role": req.role, "prompt": req.prompt, "model": req.model, "status": status, "thinking": think_acc, "text": final_text});
    emit_worker(&ch, &req, &worker_id, phase, (!ok).then_some(final_text.as_str()));
    if let Some(c) = &ch {
        c.upsert_worker(worker_val.clone());
        if c.is_finished() && !req.message_id.is_empty() {
            let (mid, wv) = (req.message_id.clone(), worker_val);
            let _ = st.db.run(move |conn| crate::db::worker_repo::upsert_message_worker(conn, &mid, &wv)).await;
        }
    }
    Ok(Json(json!({ "ok": ok, "worker_id": worker_id, "text": final_text })))
}

fn emit_worker(ch: &Option<Arc<RunChannel>>, req: &DelegateReq, wid: &str, phase: &str, text: Option<&str>) {
    if let Some(c) = ch {
        c.emit("worker", json!({"message_id": req.message_id, "worker_id": wid, "cli": req.cli, "role": req.role, "model": req.model, "phase": phase, "text": text}), &req.run_id);
    }
}

/// Workspace id from the request, or the lowercase last segment of `cwd`.
fn derive_ws_id(req: &DelegateReq) -> String {
    if !req.workspace_id.is_empty() {
        return req.workspace_id.clone();
    }
    let cwd = req.cwd.as_deref().unwrap_or("");
    std::path::Path::new(cwd).file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
}
