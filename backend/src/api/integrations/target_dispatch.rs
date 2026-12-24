//! Hybrid Target-Thread Dispatch: run a delegated task inside an existing role thread.
use super::{delegate::DelegateReq, delegate_usage};
use crate::auth::{random_hex, unix_now};
use crate::db::thread_repo::ThreadRow;
use crate::db::{cli_session_repo, run_repo, worker_repo, Db};
use crate::error::AppError;
use crate::orchestrator::handshake;
use crate::runner::process::{run_cli_process, StreamSignal};
use crate::runner::{stream::RunChannel, RunSpec};
use crate::session::{forward, gate, store};
use crate::state::AppState;
use axum::Json;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};
use tokio::sync::mpsc;

fn pick_cli(req_cli: &str, preferred: &str) -> String {
    if matches!(req_cli, "agy" | "claude" | "codex") {
        return req_cli.to_string();
    }
    if preferred.is_empty() || preferred == "auto" { "agy".into() } else { preferred.to_string() }
}

pub async fn run_in_target_thread(
    st: &AppState,
    req: &DelegateReq,
    target: ThreadRow,
    worker_id: &str,
    caller_ch: &Option<Arc<RunChannel>>,
) -> Result<Json<Value>, AppError> {
    let eff_cli = pick_cli(&req.cli, &target.preferred_cli);
    let target_run_id = format!("run_{}", random_hex::<8>()?);
    let now = unix_now();
    let user_text = format!("[Dispatch → {}]\n{}", req.role, req.prompt);
    let model = req.model.clone().filter(|m| !m.trim().is_empty()).unwrap_or_else(|| target.preferred_model.clone());
    let effort = if target.preferred_effort.trim().is_empty() { "medium".to_string() } else { target.preferred_effort.clone() };
    let base = json!({"worker_id": worker_id, "cli": eff_cli, "role": req.role, "prompt": req.prompt, "model": model, "target_thread_id": target.id});
    let (tid, rid, ut, cli, ticket) = (target.id.clone(), target_run_id.clone(), user_text.clone(), eff_cli.clone(), st.rollovers.acquire(&target.id));
    let begun = st.db.run(move |conn| ticket.and_then(|_held| {
        let (user_seq, asst_id, asst_seq) = run_repo::begin_turn(conn, &tid, &rid, &ut, &cli, now)?;
        Ok((asst_id, asst_seq, cli_session_repo::list_cli_sessions(conn, &tid)?, run_repo::recent_messages(conn, &tid, Some(user_seq), handshake::RECENT)?))
    })).await;
    let (asst_id, asst_seq, mut sessions, recent) = match begun {
        Ok(v) => v,
        Err(e) => {
            finish_worker(st, req, caller_ch, &base, "error", "", &e.to_string()).await;
            return Err(e);
        }
    };
    let target_ch = st.runs.create(&target_run_id, &target.id);
    if let Some(c) = caller_ch {
        c.upsert_worker(merge(&base, json!({"status": "running", "thinking": "", "text": "", "target_run_id": target_run_id})));
    }
    store::drop_lost(&st.db, &st.config, &eff_cli, &mut sessions).await;
    let (prompt, _) = handshake::build_turn_prompt(&target, &st.config, &eff_cli, &sessions, &recent, &user_text);
    let ctx = gate::sent_hash(&prompt);
    let spec = RunSpec {
        thread_id: target.id.clone(), workspace_id: target.workspace_id.clone(),
        cli: eff_cli.clone(), model: model.clone(), effort, execution_mode: target.execution_mode.clone(),
        cwd: PathBuf::from(target.workspace_path.as_deref().unwrap_or("/tmp")),
        attach_shared_dir: target.workspace_id.is_some(),
        native_session_id: sessions.iter().find(|s| s.cli == eff_cli).map(|s| s.native_id.clone()),
        thread_title: target.title.clone(), prompt, ephemeral: false, bwrap_ready: st.bwrap_ready,
        dispatch_depth: 1, internal_token: st.internal_token.clone(), run_id: target_run_id.clone(), message_id: asst_id.clone(),
    };
    let (sig_tx, sig_rx) = mpsc::unbounded_channel::<StreamSignal>();
    let db_turn = (st.db.clone(), forward::Turn { thread_id: target.id.clone(), cli: eff_cli.clone(), seq: asst_seq - 1 });
    let fwd = spawn_forwarder(sig_rx, Arc::clone(&target_ch), caller_ch.clone(), req, worker_id, db_turn, &target_run_id, &asst_id);
    let res = run_cli_process(&st.config, &spec, target_ch.cancel_rx(), sig_tx).await;
    let (think_acc, text_acc) = fwd.await.unwrap_or_default();
    let (ctx_tokens, usage) = res.as_ref().map(|o| (o.context_tokens, o.usage)).unwrap_or_default();
    delegate_usage::record(st, req, worker_id, (&eff_cli, &model), Some(&asst_id), usage).await;
    let (ok, final_text, sid) = match res {
        Ok(out) if out.fatal.is_none() && out.rate_limited.is_none() => (true, if out.full_text.is_empty() { text_acc } else { out.full_text }, out.session_id),
        Ok(out) => (false, out.fatal.or_else(|| out.rate_limited.map(|(_, r)| r)).unwrap_or_else(|| "Worker error".into()), out.session_id),
        Err(e) => (false, e.to_string(), None),
    };
    let status = if ok { "complete" } else { "failed" };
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
    if ok {
        target_ch.emit("done", json!({"message_id": asst_id, "cli": eff_cli, "model": model, "status": status}), &target_run_id);
    } else {
        target_ch.emit("error", json!({"message_id": asst_id, "code": "cli_error", "message": final_text, "retryable": false}), &target_run_id);
    }
    target_ch.mark_finished();
    finish_worker(st, req, caller_ch, &base, if ok { "done" } else { "error" }, &think_acc, &final_text).await;
    Ok(Json(json!({ "ok": ok, "worker_id": worker_id, "target_thread_id": target.id, "text": final_text })))
}
fn merge(base: &Value, extra: Value) -> Value {
    let mut v = base.clone();
    if let (Some(o), Value::Object(e)) = (v.as_object_mut(), extra) { o.extend(e); }
    v
}

async fn finish_worker(st: &AppState, req: &DelegateReq, ch: &Option<Arc<RunChannel>>, base: &Value, phase: &str, think: &str, text: &str) {
    let Some(c) = ch else { return };
    let wv = merge(base, json!({"status": phase, "thinking": think, "text": text}));
    let ev_text = (phase == "error").then_some(text);
    c.emit("worker", merge(base, json!({"message_id": req.message_id, "phase": phase, "text": ev_text})), &req.run_id);
    c.upsert_worker(wv.clone());
    if c.is_finished() && !req.message_id.is_empty() {
        let mid = req.message_id.clone();
        let _ = st.db.run(move |conn| worker_repo::upsert_message_worker(conn, &mid, &wv)).await;
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_forwarder(
    mut rx: mpsc::UnboundedReceiver<StreamSignal>, tch: Arc<RunChannel>, cch: Option<Arc<RunChannel>>,
    req: &DelegateReq, wid: &str, (db, turn): (Db, forward::Turn), trid: &str, amid: &str,
) -> tokio::task::JoinHandle<(String, String)> {
    let (wid, cli, trid, amid) = (wid.to_string(), turn.cli.clone(), trid.to_string(), amid.to_string());
    let (cmid, crid, role) = (req.message_id.clone(), req.run_id.clone(), req.role.clone());
    tokio::spawn(async move {
        let (mut think, mut text) = (String::new(), String::new());
        while let Some(sig) = rx.recv().await {
            let (is_think, delta) = match sig {
                StreamSignal::Session(id) => { forward::bind(&db, &turn, id).await; continue; }
                StreamSignal::Token(t) => { tch.emit("token", json!({"message_id": amid, "text": t}), &trid); (false, t) }
                StreamSignal::Thinking(t) => { tch.emit("thinking", json!({"message_id": amid, "text": t}), &trid); (true, t) }
                StreamSignal::Tool { tool_id, name, phase, summary } => {
                    let msg = format!("\n[tool: {name}] {summary}\n");
                    tch.emit("tool", json!({"tool_id": tool_id, "name": name, "phase": phase, "summary": summary}), &trid);
                    if name.is_empty() { continue; }
                    (true, msg)
                }
                _ => continue,
            };
            if is_think { think.push_str(&delta) } else { text.push_str(&delta) }
            if let Some(c) = &cch {
                c.append_worker_delta(&wid, is_think, &delta);
                let ph = if is_think { "thinking" } else { "token" };
                c.emit("worker", json!({"message_id": cmid, "worker_id": wid, "cli": cli, "role": role, "phase": ph, "text": delta}), &crid);
            }
        }
        (think, text)
    })
}
