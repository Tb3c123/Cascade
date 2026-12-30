//! Chạy một job giao việc: xếp hàng, chạy CLI, và luôn đóng thẻ worker kể cả khi lỗi hay panic.
use super::delegate::DelegateReq;
use super::delegate_card::{begin, card, close_failed, publish};
use super::delegate_jobs::Job;
use super::delegate_scope::{self, ScopeGuard};
use super::{delegate_forward, delegate_route, delegate_usage, target_dispatch};
use crate::db::{lifecycle_repo, thread_repo::ThreadRow};
use crate::error::AppError;
use crate::factory::bridge;
use crate::roles::{verify_guard, worker, RoleItem};
use crate::runner::process::{run_cli_process, StreamSignal};
use crate::runner::stream::RunChannel;
use crate::runner::RunSpec;
use crate::skills::record::Owner;
use crate::state::AppState;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;

pub(super) struct Task {
    pub st: AppState,
    pub req: DelegateReq,
    pub target: Option<ThreadRow>,
    /// Vai đang bật, tra một lần lúc nhận việc.
    pub role: Option<RoleItem>,
    pub job: Arc<Job>,
    pub parent: Option<Arc<RunChannel>>,
    pub hold: ScopeGuard,
    /// Bước Factory đã mở cho job này.
    pub step: Option<bridge::Opened>,
}

/// Thẻ `running` (kể cả lúc còn xếp hàng) và sự kiện `started`.
pub(super) async fn announce(t: &Task) {
    let wv = card(&t.req, &t.job.worker_id, "running", "", "");
    publish(&t.st, &t.req, &t.parent, wv).await;
}

/// Chạy job trong task riêng để bắt được panic, rồi báo kết quả cho người đang chờ.
pub(super) async fn supervise(t: Task) -> Result<Value, AppError> {
    let (st, job, parent, step) = (t.st.clone(), t.job.clone(), t.parent.clone(), t.step.clone());
    let meta = card(&t.req, &job.worker_id, "error", "", "");
    let (run_id, message_id) = (t.req.run_id.clone(), t.req.message_id.clone());
    let res = tokio::spawn(run(t)).await.unwrap_or_else(|e| Err(AppError::Internal(format!("Worker bị gián đoạn: {e}"))));
    if let Err(e) = &res {
        close_failed(&st, (&run_id, &message_id), &parent, meta, &e.to_string()).await;
    }
    let mut res = res.map(|mut v| {
        v["status"] = json!(if v["cancelled"] == true { "cancelled" } else if v["ok"] == true { "done" } else { "error" });
        v
    });
    let mut outcome = match &res {
        Ok(v) => v.clone(),
        Err(e) => json!({"ok": false, "cancelled": false, "status": "error", "worker_id": job.worker_id, "text": e.to_string()}),
    };
    if let Some(step) = &step {
        let status = match outcome["status"].as_str() { Some("done") => "done", Some("cancelled") => "cancelled", _ => "failed" };
        let cli = parent.as_ref().and_then(|c| c.snapshot_workers().into_iter().find(|w| w["worker_id"] == outcome["worker_id"]))
            .and_then(|w| w["cli"].as_str().map(str::to_string));
        bridge::close(&st, step, status, cli, outcome["text"].as_str().unwrap_or("")).await;
        // Lead cần `step_id` để báo kết quả QC.
        if step.stage == "qc" && status == "done" {
            outcome["step_id"] = json!(step.step_id);
            if let Ok(v) = &mut res { v["step_id"] = json!(step.step_id); }
        }
    }
    job.done.send_replace(Some(outcome));
    res
}

async fn run(t: Task) -> Result<Value, AppError> {
    let Task { st, mut req, target, role, job, parent, hold: _hold, step: _ } = t;
    // Lượt Lead kết thúc thì worker chạy nền không còn ai nhận kết quả: không spawn nữa.
    let orphaned = |req: &DelegateReq| req.async_mode && parent.as_ref().is_some_and(|p| p.is_finished());
    if let Some(target) = target {
        let cli = target_dispatch::pick_cli(&req.cli, &target.preferred_cli, target.is_remote_run);
        let mut queued = card(&req, &job.worker_id, "running", "", "");
        queued["cli"] = json!(cli);
        publish(&st, &req, &parent, queued).await;
        let slot = st.delegates.acquire(&cli, &job.channel).await;
        if slot.is_some() { begin(&req, &parent, &job.worker_id); }
        if orphaned(&req) {
            job.channel.cancel();
        }
        return target_dispatch::run_in_target_thread(&st, &req, target, &job, &parent, role.as_ref()).await;
    }
    // Từ đây `req.cli`/`req.model` là giá trị router đã chọn.
    let effort = delegate_route::resolve(&st, &mut req, role.as_ref()).await?;
    let wid = job.worker_id.as_str();
    publish(&st, &req, &parent, card(&req, wid, "running", "", "")).await;
    let slot = st.delegates.acquire(&req.cli, &job.channel).await;
    if slot.is_some() { begin(&req, &parent, wid); }
    let cwd = req.cwd.as_deref().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let mode = worker::effective_mode(role.as_ref(), req.execution_mode.clone().unwrap_or_else(|| "auto".into()));
    let mut spec = RunSpec {
        thread_id: req.thread_id.clone(),
        workspace_id: None,
        cli: req.cli.clone(),
        model: req.model.clone().unwrap_or_default(),
        effort,
        execution_mode: mode,
        cwd,
        attach_shared_dir: false,
        native_session_id: None,
        thread_title: format!("Worker {}", req.role),
        prompt: format!("{}{}", req.prompt, delegate_scope::prompt_note(req.scope.as_deref(), req.async_mode)),
        ephemeral: true,
        bwrap_ready: st.bwrap_ready,
        dispatch_depth: 1,
        internal_token: String::new(),
        run_id: String::new(),
        message_id: String::new(), strict_read_only: false,
    };
    if let Some(note) = worker::worker_note(&st.config, Some(&req.cli), role.as_ref()) { spec.prompt.insert_str(0, &note); }
    let owner = Owner { run_id: &req.run_id, message_id: &req.message_id, worker_id: Some(wid) };
    worker::save_skills(&st, parent.as_deref(), owner, &req.cli, role.as_ref()).await;
    let (sig_tx, sig_rx) = mpsc::unbounded_channel::<StreamSignal>();
    let fwd = delegate_forward::spawn(sig_rx, parent.clone(), st.db.clone(), &req, wid);
    if orphaned(&req) {
        job.channel.cancel();
    }
    let guard = verify_guard::begin(&spec.execution_mode, &spec.cwd).await;
    let res = run_cli_process(&st.config, &spec, job.channel.cancel_rx(), sig_tx).await;
    let usage = res.as_ref().ok().and_then(|out| out.usage);
    delegate_usage::record(&st, &req, wid, (&req.cli, req.model.as_deref().unwrap_or("")), None, usage).await;
    // Chỉ agy lưu hội thoại của worker ephemeral lên đĩa.
    if let Some(sid) = res.as_ref().ok().and_then(|out| out.session_id.clone()).filter(|_| req.cli == "agy") {
        let tid = req.thread_id.clone();
        if let Err(e) = st.db.run(move |c| lifecycle_repo::record_new(c, "agy", &sid, &tid, Some("worker"))).await {
            tracing::warn!("Không ghi được vòng đời phiên worker: {e}");
        }
    }
    let (think_acc, text_acc) = fwd.await.unwrap_or_default();
    let cancelled = matches!(&res, Ok(out) if out.cancelled);
    let (ok, mut final_text) = match res {
        Ok(out) if out.cancelled || (out.fatal.is_none() && out.rate_limited.is_none()) => (!cancelled, if out.full_text.is_empty() { text_acc } else { out.full_text }),
        Ok(out) => (false, out.fatal.or_else(|| out.rate_limited.map(|(_, r)| r)).unwrap_or_else(|| "Worker error".into())),
        Err(e) => (false, e.to_string()),
    };
    let dirty = match guard { Some(g) => g.finish().await, None => Vec::new() };
    verify_guard::warn(&mut final_text, &dirty);
    let status = if cancelled { "cancelled" } else if ok { "done" } else { "error" };
    publish(&st, &req, &parent, card(&req, wid, status, &think_acc, &final_text)).await;
    let mut out = json!({ "ok": ok, "cancelled": cancelled, "worker_id": wid, "text": final_text });
    verify_guard::mark(&mut out, dirty);
    Ok(out)
}
