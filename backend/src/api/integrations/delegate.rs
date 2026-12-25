//! Internal sub-agent delegation endpoint with live SSE worker streaming.
use super::{crew_bridge, delegate_forward, delegate_route, delegate_usage, target_dispatch};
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
    Json(req): Json<DelegateReq>,
) -> Result<Json<Value>, AppError> {
    let tok = headers.get("x-internal-token").and_then(|v| v.to_str().ok()).unwrap_or("");
    if tok != st.internal_token {
        return Err(AppError::Unauthorized("Invalid internal token".into()));
    }
    if req.dispatch_depth >= 1 {
        return Err(AppError::Forbidden("Không cho phép delegate lồng nhau ở phiên dispatch.".into()));
    }
    // Tách task: Dừng kill luôn MCP gọi vào đây, Axum hủy handler nhưng worker vẫn phải lưu trạng thái.
    tokio::spawn(run_delegate(st, req)).await.map_err(|e| AppError::Internal(format!("Worker bị gián đoạn: {e}")))?
}

async fn run_delegate(st: AppState, mut req: DelegateReq) -> Result<Json<Value>, AppError> {
    let worker_id = format!("w-{}", WORKER_SEQ.fetch_add(1, Ordering::Relaxed));
    let ch = (!req.run_id.is_empty()).then(|| st.runs.get(&req.run_id)).flatten();
    if ch.as_ref().is_some_and(|c| c.is_cancelled()) {
        return Ok(Json(json!({ "ok": false, "cancelled": true, "worker_id": worker_id, "text": "Đã dừng theo yêu cầu." })));
    }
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
    let seat = crew_bridge::on_delegate_start(&st, &req.thread_id, &req.role, &req.cli, &req.prompt).await;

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
    let (_dummy_tx, cancel_rx) = match &ch {
        Some(c) => (None, c.cancel_rx()),
        None => { let (tx, rx) = watch::channel(false); (Some(tx), rx) }
    };
    let (sig_tx, sig_rx) = mpsc::unbounded_channel::<StreamSignal>();
    let fwd = delegate_forward::spawn(sig_rx, ch.clone(), &req, &worker_id, crew_bridge::LiveSeat::new(&st, seat.clone()));

    let res = run_cli_process(&st.config, &spec, cancel_rx, sig_tx).await;
    let usage = res.as_ref().ok().and_then(|out| out.usage);
    delegate_usage::record(&st, &req, &worker_id, (&req.cli, req.model.as_deref().unwrap_or("")), None, usage).await;
    let (think_acc, text_acc) = fwd.await.unwrap_or_default();
    let cancelled = matches!(&res, Ok(out) if out.cancelled);
    let (ok, final_text) = match res {
        Ok(out) if out.cancelled || (out.fatal.is_none() && out.rate_limited.is_none()) => (!cancelled, if out.full_text.is_empty() { text_acc } else { out.full_text }),
        Ok(out) => (false, out.fatal.or_else(|| out.rate_limited.map(|(_, r)| r)).unwrap_or_else(|| "Worker error".into())),
        Err(e) => (false, e.to_string()),
    };
    let status = if cancelled { "cancelled" } else if ok { "done" } else { "error" };
    if let Some((sid, name)) = &seat { crew_bridge::on_delegate_finish(&st, sid, name, status, &final_text).await; }
    let worker_val = json!({"worker_id": worker_id, "cli": req.cli, "role": req.role, "prompt": req.prompt, "model": req.model, "status": status, "thinking": think_acc, "text": final_text});
    emit_worker(&ch, &req, &worker_id, status, (status == "error").then_some(final_text.as_str()));
    if let Some(c) = &ch {
        c.upsert_worker(worker_val.clone());
        if (c.is_finished() || c.is_cancelled()) && !req.message_id.is_empty() {
            let (mid, wv) = (req.message_id.clone(), worker_val);
            let _ = st.db.run(move |conn| crate::db::worker_repo::upsert_message_worker(conn, &mid, &wv)).await;
        }
    }
    Ok(Json(json!({ "ok": ok, "cancelled": cancelled, "worker_id": worker_id, "text": final_text })))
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
