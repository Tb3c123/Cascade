//! Turn execution loop: Cross-CLI Handshake, Safe 429 Failover & Context Guard.
use crate::auth::unix_now;
use crate::db::{cli_session_repo, run_repo, thread_repo::ThreadRow, usage_repo};
use crate::orchestrator::handshake::build_turn_prompt;
use crate::orchestrator::router::RouteCandidate;
use crate::orchestrator::settings::ContextGuardConfig;
use crate::runner::{process::{run_cli_process, StreamSignal}, stream::RunChannel, RunSpec};
use crate::state::AppState;
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;
pub struct TurnJob {
    pub thread: ThreadRow,
    pub run_id: String,
    pub msg_id: String,
    pub asst_seq: i64,
    pub user_prompt: String,
    pub candidates: Vec<RouteCandidate>,
    pub guard_cfg: ContextGuardConfig,
    pub ch: Arc<RunChannel>,
}

pub fn spawn_turn(st: AppState, job: TurnJob) {
    tokio::spawn(async move {
        run_turn_loop(st, job.thread, job.run_id, job.msg_id, job.asst_seq, job.user_prompt, job.candidates, job.guard_cfg, job.ch).await;
    });
}

#[allow(clippy::too_many_arguments)]
async fn run_turn_loop(
    st: AppState, thread: ThreadRow, run_id: String, msg_id: String, asst_seq: i64,
    user_prompt: String, candidates: Vec<RouteCandidate>, guard_cfg: ContextGuardConfig, ch: Arc<RunChannel>,
) {
    let tid = thread.id.clone();
    let (sessions, recent) = st.db.run(move |conn| {
        Ok((cli_session_repo::list_cli_sessions(conn, &tid)?, run_repo::recent_messages(conn, &tid, None, 16)?))
    }).await.unwrap_or_default();
    let cwd = PathBuf::from(thread.workspace_path.as_deref().unwrap_or("/tmp"));
    let total = candidates.len();
    let mut carry_text = String::new();
    for (idx, cand) in candidates.into_iter().enumerate() {
        let (mut prompt, handoff) = build_turn_prompt(&thread, &st.config, &cand.cli, &sessions, &recent, &user_prompt);
        if !carry_text.is_empty() {
            prompt.push_str(&format!("\n\n[Phần đã trả lời trước khi chuyển CLI — hãy tiếp tục hoàn thành phần còn lại, không lặp lại]\n{carry_text}"));
        }
        if let Some(h) = handoff { ch.emit("handoff", json!(h), &run_id); }
        let native_id = sessions.iter().find(|s| s.cli == cand.cli).map(|s| s.native_id.clone());
        let spec = RunSpec {
            thread_id: thread.id.clone(), workspace_id: thread.workspace_id.clone(),
            cli: cand.cli.clone(), model: cand.model.clone(), effort: cand.effort.clone(),
            execution_mode: thread.execution_mode.clone(), cwd: cwd.clone(),
            attach_shared_dir: thread.workspace_id.is_some(), native_session_id: native_id,
            thread_title: thread.title.clone(), prompt, ephemeral: false, bwrap_ready: st.bwrap_ready, dispatch_depth: 0,
            internal_token: st.internal_token.clone(), run_id: run_id.clone(), message_id: msg_id.clone(),
        };
        let (sig_tx, sig_rx) = mpsc::unbounded_channel::<StreamSignal>();
        let fwd = spawn_forwarder(sig_rx, Arc::clone(&ch), run_id.clone(), msg_id.clone(), cand.cli.clone());
        let proc_res = run_cli_process(&st.config, &spec, ch.cancel_rx(), sig_tx).await;
        let _ = fwd.await;
        match proc_res {
            Ok(out) => {
                if let Some((retry_after, reason)) = out.rate_limited {
                    let cd_until = unix_now() + (retry_after as i64);
                    let _ = st.quota.record_cooldown(&st.db, &cand.cli, Some(cd_until)).await;
                    if !out.had_side_effect && idx + 1 < total {
                        if !out.full_text.trim().is_empty() { carry_text = out.full_text.clone(); }
                        ch.emit("failover", json!({ "from_cli": cand.cli, "from_model": cand.model, "reason": reason, "cooldown_until": cd_until }), &run_id);
                        continue;
                    }
                    persist_finish(&st, &thread.id, &msg_id, &cand.cli, &out.full_text, "failed", asst_seq, out.session_id.as_deref(), out.usage, &guard_cfg).await;
                    ch.emit("error", json!({ "message_id": msg_id, "code": "rate_limited", "message": reason, "retryable": true }), &run_id);
                    return ch.mark_finished();
                }
                if let Some(err_msg) = out.fatal {
                    persist_finish(&st, &thread.id, &msg_id, &cand.cli, &out.full_text, "failed", asst_seq, out.session_id.as_deref(), out.usage, &guard_cfg).await;
                    ch.emit("error", json!({ "message_id": msg_id, "code": "cli_error", "message": err_msg, "retryable": false }), &run_id);
                    return ch.mark_finished();
                }
                let status = if out.cancelled { "cancelled" } else { "complete" };
                let mut full_text = if carry_text.is_empty() { out.full_text } else { format!("{carry_text}\n\n{}", out.full_text) };
                if status == "complete" {
                    if let Some(q) = ch.take_question() { crate::runner::question::append_tag(&mut full_text, &q); }
                    full_text = crate::runner::question::normalize_content(&full_text);
                    if let Some((_, q)) = crate::runner::question::find_in_text(&full_text) { ch.emit("question", json!({ "message_id": msg_id, "cli": cand.cli, "question": q }), &run_id); }
                    let workers = ch.snapshot_workers();
                    if !workers.is_empty() { full_text.push_str(&format!("\n[CASCADE_WORKERS]{}[/CASCADE_WORKERS]", json!(workers))); }
                    crate::orchestrator::context_bridge::append_workspace_context(&st.config, thread.workspace_id.as_deref(), &cand.cli, &full_text);
                }
                let (guard, turns, roll_t) = persist_finish(&st, &thread.id, &msg_id, &cand.cli, &full_text, status, asst_seq, out.session_id.as_deref(), out.usage, &guard_cfg).await;
                ch.emit("done", json!({ "message_id": msg_id, "cli": cand.cli, "model": cand.model, "status": status, "context_guard": guard, "turn_count": turns, "rollover_turns": roll_t }), &run_id);
                return ch.mark_finished();
            }
            Err(err) => {
                if idx + 1 < total && matches!(err, crate::error::AppError::Conflict(_)) {
                    ch.emit("failover", json!({ "from_cli": cand.cli, "from_model": cand.model, "reason": err.to_string(), "cooldown_until": serde_json::Value::Null }), &run_id);
                    continue;
                }
                persist_finish(&st, &thread.id, &msg_id, &cand.cli, "", "failed", asst_seq, None, None, &guard_cfg).await;
                ch.emit("error", json!({ "message_id": msg_id, "code": err.code(), "message": err.to_string(), "retryable": false }), &run_id);
                return ch.mark_finished();
            }
        }
    }
    ch.mark_finished();
}
#[allow(clippy::too_many_arguments)]
async fn persist_finish(
    st: &AppState, tid: &str, mid: &str, cli: &str, text: &str, status: &str, asst_seq: i64,
    sid: Option<&str>, usage: Option<(i64, i64, i64)>, gcfg: &ContextGuardConfig,
) -> (String, i64, i64) {
    let (mid_s, cli_s, txt_s, st_s, tid_s, rid_s) = (mid.to_string(), cli.to_string(), text.to_string(), status.to_string(), tid.to_string(), format!("{mid}-{asst_seq}"));
    let sid_o = sid.map(str::to_string);
    let (add_b, warn_t, roll_t, warn_b, roll_b) = (text.len() as i64, i64::from(gcfg.warn_turns), i64::from(gcfg.rollover_turns), gcfg.warn_bytes as i64, gcfg.rollover_bytes as i64);
    st.db.run(move |conn| {
        let now = unix_now();
        run_repo::finish_assistant_message(conn, &mid_s, &cli_s, &txt_s, &st_s, now)?;
        if let Some((in_t, out_t, micro)) = usage {
            usage_repo::record_usage_event(conn, &usage_repo::UsageEventInput {
                cli: &cli_s, source: "stream", source_key: &rid_s, message_id: Some(&mid_s),
                observed_at: now, input_tokens: in_t, output_tokens: out_t, cost_micro_usd: micro,
            })?;
        }
        let mut turns = 0;
        if let Some(native_id) = sid_o {
            let (count, bytes) = run_repo::upsert_session_progress(conn, &tid_s, &cli_s, &native_id, asst_seq, add_b, now)?;
            turns = count;
            if turns >= roll_t || bytes >= roll_b { return Ok(("rollover_due".into(), turns, roll_t)); }
            if turns >= warn_t || bytes >= warn_b { return Ok(("warn".into(), turns, roll_t)); }
        }
        Ok(("none".into(), turns, roll_t))
    }).await.unwrap_or_else(|_| ("none".into(), 0, roll_t))
}

fn spawn_forwarder(
    mut rx: mpsc::UnboundedReceiver<StreamSignal>, ch: Arc<RunChannel>, rid: String, mid: String, cli: String,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        while let Some(sig) = rx.recv().await {
            match sig {
                StreamSignal::Token(t) => ch.emit("token", json!({ "message_id": mid, "text": t }), &rid),
                StreamSignal::Thinking(t) => ch.emit("thinking", json!({ "message_id": mid, "text": t }), &rid),
                StreamSignal::Tool { tool_id, name, phase, summary } => ch.emit("tool", json!({ "tool_id": tool_id, "name": name, "phase": phase, "summary": summary }), &rid),
                StreamSignal::Question(question) => ch.emit("question", json!({ "message_id": mid, "cli": cli, "question": question }), &rid),
                StreamSignal::Usage { in_tok, out_tok, cost_micro_usd } => ch.emit("usage", json!({ "cli": cli, "input_tokens": in_tok, "output_tokens": out_tok, "cost_micro_usd": cost_micro_usd }), &rid),
            }
        }
    })
}
