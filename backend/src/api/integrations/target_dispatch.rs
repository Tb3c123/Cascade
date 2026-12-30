//! Hybrid Target-Thread Dispatch: run a delegated task inside an existing role thread.
use super::{crew_bridge, delegate::DelegateReq, delegate_card, delegate_jobs::Job, delegate_scope, delegate_usage, target_forward};
use crate::auth::{random_hex, unix_now};
use crate::db::thread_repo::ThreadRow;
use crate::db::{cli_session_repo, run_repo};
use crate::error::AppError;
use crate::orchestrator::{handshake, settings::load_settings};
use crate::roles::{mention, verify_guard, worker, RoleItem};
use crate::runner::process::{run_cli_process, StreamSignal};
use crate::runner::{stream::RunChannel, RunSpec};
use crate::session::{forward, gate, rotate, store};
use crate::skills::record::{save_assigned, Owner};
use crate::state::AppState;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};
use tokio::sync::mpsc;

pub(super) fn pick_cli(req_cli: &str, preferred: &str, remote: bool) -> String {
    if matches!(req_cli, "agy" | "claude" | "codex") {
        return req_cli.to_string();
    }
    let fallback = if remote { "claude" } else { "agy" };
    if preferred.is_empty() || preferred == "auto" { fallback.into() } else { preferred.to_string() }
}

pub async fn run_in_target_thread(
    st: &AppState,
    req: &DelegateReq,
    target: ThreadRow,
    job: &Job,
    caller_ch: &Option<Arc<RunChannel>>,
    role: Option<&RoleItem>,
) -> Result<Value, AppError> {
    let worker_id = job.worker_id.as_str();
    // CLI cấu hình cho vai đứng trước CLI của Thread đích (lượt remote không chạy agy).
    let pinned = role.and_then(RoleItem::pinned_cli).filter(|c| req.cli == "auto" && !(target.is_remote_run && *c == "agy"));
    let eff_cli = pick_cli(pinned.unwrap_or(&req.cli), &target.preferred_cli, target.is_remote_run);
    if job.channel.is_cancelled() || caller_ch.as_ref().is_some_and(|c| c.is_cancelled()) {
        let base = json!({"worker_id": worker_id, "cli": eff_cli, "role": req.role, "prompt": req.prompt, "model": req.model, "target_thread_id": target.id});
        finish_worker(st, req, caller_ch, &base, "cancelled", "", "").await;
        return Ok(json!({ "ok": false, "cancelled": true, "worker_id": worker_id, "text": "Đã dừng theo yêu cầu." }));
    }
    let target_run_id = format!("run_{}", random_hex::<8>()?);
    let now = unix_now();
    let user_text = format!("[Dispatch → {}]\n{}", req.role, req.prompt);
    let model = req.model.clone().filter(|m| !m.trim().is_empty()).unwrap_or_else(|| if pinned.is_some_and(|c| c != target.preferred_cli) { String::new() } else { target.preferred_model.clone() });
    let effort = if target.preferred_effort.trim().is_empty() { "medium".to_string() } else { target.preferred_effort.clone() };
    let base = json!({"worker_id": worker_id, "cli": eff_cli, "role": req.role, "prompt": req.prompt, "model": model, "target_thread_id": target.id});
    let (tid, rid, ut, cli, ticket) = (target.id.clone(), target_run_id.clone(), user_text.clone(), eff_cli.clone(), st.rollovers.acquire(&target.id));
    let begun = st.db.run(move |conn| ticket.and_then(|_held| {
        // Đọc trước khi mở lượt: lỗi ở đây không để lại tin treo.
        let guard = load_settings(conn)?.context_guard;
        let (user_seq, asst_id, asst_seq) = run_repo::begin_turn(conn, &tid, &rid, &ut, &cli, now)?;
        Ok((asst_id, asst_seq, cli_session_repo::list_cli_sessions(conn, &tid)?, run_repo::recent_messages(conn, &tid, Some(user_seq), handshake::RECENT)?, guard))
    })).await;
    let (asst_id, asst_seq, mut sessions, recent, guard) = match begun {
        Ok(v) => v,
        Err(e) => {
            finish_worker(st, req, caller_ch, &base, "error", "", &e.to_string()).await;
            return Err(e);
        }
    };
    let seat = crew_bridge::on_delegate_start(st, &req.thread_id, &req.role, &eff_cli, &req.prompt).await;
    let target_ch = st.runs.create(&target_run_id, &target.id);
    if let Some(c) = caller_ch {
        c.attach_child(&target_ch);
        c.upsert_worker(merge(&base, json!({"status": "running", "thinking": "", "text": "", "target_run_id": target_run_id})));
    }
    job.channel.attach_child(&target_ch);
    store::drop_lost(&st.db, &st.config, &eff_cli, &mut sessions).await;
    let rotated = rotate::apply(&st.db, (&st.config, &guard), &target, (&eff_cli, &model), asst_seq - 1, false, &mut sessions).await;
    let (mut prompt, _) = handshake::build_turn_prompt(&target, &st.config, &eff_cli, &sessions, &recent, &user_text);
    let ctx = gate::sent_hash(&prompt);
    prompt.push_str(&delegate_scope::prompt_note(req.scope.as_deref(), req.async_mode));
    // `scope: []` là chỉ đọc, kể cả khi Thread đích đang ở chế độ ghi.
    let mode = if req.scope.as_ref().is_some_and(Vec::is_empty) { "plan".into() } else { target.execution_mode.clone() };
    let mode = worker::effective_mode(role, mode);
    if let Some(note) = worker::worker_note(role) { mention::inject(&mut prompt, &user_text, &note); }
    let mut spec = RunSpec {
        thread_id: target.id.clone(), workspace_id: target.workspace_id.clone(),
        cli: eff_cli.clone(), model: model.clone(), effort, execution_mode: mode,
        cwd: PathBuf::from(target.workspace_path.as_deref().unwrap_or("/tmp")),
        attach_shared_dir: target.workspace_id.is_some(),
        native_session_id: sessions.iter().find(|s| s.cli == eff_cli).map(|s| s.native_id.clone()),
        thread_title: target.title.clone(), prompt, ephemeral: false, bwrap_ready: st.bwrap_ready,
        dispatch_depth: 1, internal_token: st.internal_token.clone(), run_id: target_run_id.clone(), message_id: asst_id.clone(), strict_read_only: false,
    };
    spec.restrict(target.is_remote_run);
    // Skill gắn ở Thread đích hiện ở cả hai nơi: tin của Thread đó và thẻ worker trên tin của Lead.
    save_assigned(st, Some(&target_ch), Owner { run_id: &target_run_id, message_id: &asst_id, worker_id: None }, &eff_cli, &target).await;
    save_assigned(st, caller_ch.as_deref(), Owner { run_id: &req.run_id, message_id: &req.message_id, worker_id: Some(worker_id) }, &eff_cli, &target).await;
    worker::save_skills(st, Some(&target_ch), Owner { run_id: &target_run_id, message_id: &asst_id, worker_id: None }, &eff_cli, role).await;
    worker::save_skills(st, caller_ch.as_deref(), Owner { run_id: &req.run_id, message_id: &req.message_id, worker_id: Some(worker_id) }, &eff_cli, role).await;
    let (sig_tx, sig_rx) = mpsc::unbounded_channel::<StreamSignal>();
    let db_turn = (st.db.clone(), forward::Turn { thread_id: target.id.clone(), cli: eff_cli.clone(), seq: asst_seq - 1, fresh: spec.native_session_id.is_none(), rotated });
    let fwd = target_forward::spawn(sig_rx, Arc::clone(&target_ch), caller_ch.clone(), req, worker_id, db_turn, &target_run_id, &asst_id, crew_bridge::LiveSeat::new(st, seat.clone()));
    let guard = verify_guard::begin(&spec.execution_mode, &spec.cwd).await;
    let res = run_cli_process(&st.config, &spec, target_ch.cancel_rx(), sig_tx).await;
    let (think_acc, text_acc) = fwd.await.unwrap_or_default();
    let (ctx_tokens, usage) = res.as_ref().map(|o| (o.context_tokens, o.usage)).unwrap_or_default();
    delegate_usage::record(st, req, worker_id, (&eff_cli, &model), Some(&asst_id), usage).await;
    let cancelled = matches!(&res, Ok(out) if out.cancelled);
    let (ok, mut final_text, sid) = match res {
        Ok(out) if out.cancelled || (out.fatal.is_none() && out.rate_limited.is_none()) => (!cancelled, if out.full_text.is_empty() { text_acc } else { out.full_text }, out.session_id),
        Ok(out) => (false, out.fatal.or_else(|| out.rate_limited.map(|(_, r)| r)).unwrap_or_else(|| "Worker error".into()), out.session_id),
        Err(e) => (false, e.to_string(), None),
    };
    let dirty = match guard { Some(g) => g.finish().await, None => Vec::new() };
    verify_guard::warn(&mut final_text, &dirty);
    let (status, phase) = if cancelled { ("cancelled", "cancelled") } else if ok { ("complete", "done") } else { ("failed", "error") };
    let (mid, cli, txt, tid, add_b) = (asst_id.clone(), eff_cli.clone(), final_text.clone(), target.id.clone(), final_text.len() as i64);
    let _ = st.db.run(move |conn| {
        let now = unix_now();
        run_repo::finish_assistant_message(conn, &mid, &cli, &txt, status, now)?;
        if let Some(native_id) = sid {
            run_repo::upsert_session_progress(conn, &tid, &cli, &native_id, asst_seq, add_b, now)?;
            store::record_context_size(conn, &tid, &cli, ctx_tokens)?;
            if let Some(hash) = &ctx { store::mark_context(conn, &tid, &cli, hash)?; }
        }
        Ok(())
    }).await;
    if ok || cancelled {
        target_ch.emit("done", json!({"message_id": asst_id, "cli": eff_cli, "model": model, "status": status}), &target_run_id);
    } else {
        target_ch.emit("error", json!({"message_id": asst_id, "code": "cli_error", "message": final_text, "retryable": false}), &target_run_id);
    }
    target_ch.mark_finished();
    if let Some((sid, name)) = &seat { crew_bridge::on_delegate_finish(st, sid, name, phase, &final_text).await; }
    finish_worker(st, req, caller_ch, &base, phase, &think_acc, &final_text).await;
    let mut out = json!({ "ok": ok, "cancelled": cancelled, "worker_id": worker_id, "target_thread_id": target.id, "text": final_text });
    verify_guard::mark(&mut out, dirty);
    Ok(out)
}
fn merge(base: &Value, extra: Value) -> Value {
    let mut v = base.clone();
    if let (Some(o), Value::Object(e)) = (v.as_object_mut(), extra) { o.extend(e); }
    v
}

async fn finish_worker(st: &AppState, req: &DelegateReq, ch: &Option<Arc<RunChannel>>, base: &Value, phase: &str, think: &str, text: &str) {
    delegate_card::publish(st, req, ch, merge(base, json!({"status": phase, "thinking": think, "text": text}))).await;
}
