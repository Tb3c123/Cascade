//! Turn execution loop: Cross-CLI Handshake, Safe 429 Failover & Context Guard.
use crate::auth::unix_now;
use crate::db::{cli_session_repo, run_repo, thread_repo::ThreadRow};
use crate::orchestrator::handshake::{build_turn_prompt, RECENT};
use crate::orchestrator::router::RouteCandidate;
use crate::orchestrator::turn_end;
use crate::roles::{mention, worker, RoleItem};
use crate::session::{context_size::ContextGuardConfig, forward, gate, rotate, store};
use crate::runner::{process::{run_cli_process, StreamSignal}, stream::RunChannel, RunSpec};
use crate::skills::record::{save_assigned, Owner};
use crate::state::AppState;
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;

mod persist;
use persist::{halted, persist_finish};

pub struct TurnJob {
    pub thread: ThreadRow,
    pub run_id: String,
    pub msg_id: String,
    pub asst_seq: i64,
    pub user_prompt: String,
    pub candidates: Vec<RouteCandidate>,
    pub guard_cfg: ContextGuardConfig,
    pub ch: Arc<RunChannel>,
    pub strict_read_only: bool,
    /// Vai được gọi thẳng bằng `@vai` ở đầu tin.
    pub direct_role: Option<RoleItem>,
}

pub fn spawn_turn(st: AppState, job: TurnJob) {
    tokio::spawn(run_turn_loop(st, job));
}

async fn run_turn_loop(st: AppState, job: TurnJob) {
    let TurnJob { thread, run_id, msg_id, asst_seq, user_prompt, candidates, guard_cfg, ch, strict_read_only, direct_role } = job;
    let direct = direct_role.as_ref().filter(|_| !strict_read_only);
    let tid = thread.id.clone();
    let (mut sessions, recent) = st.db.run(move |conn| {
        Ok((cli_session_repo::list_cli_sessions(conn, &tid)?, run_repo::recent_messages(conn, &tid, Some(asst_seq - 1), RECENT)?))
    }).await.unwrap_or_default();
    let cwd = PathBuf::from(thread.workspace_path.as_deref().unwrap_or("/tmp"));
    let snap = if thread.workspace_id.is_some() { Some(turn_end::snapshot_saved(&st, &thread.id, &cwd).await) } else { None };
    let total = candidates.len();
    let mut carry_text = String::new();
    for (idx, cand) in candidates.into_iter().enumerate() {
        let lost = store::drop_lost(&st.db, &st.config, &cand.cli, &mut sessions).await;
        if lost { ch.emit("token", json!({ "message_id": msg_id, "text": store::LOST_NOTE }), &run_id); }
        let rotated = rotate::apply(&st.db, (&st.config, &guard_cfg), &thread, (&cand.cli, &cand.model), asst_seq - 1, strict_read_only, &mut sessions).await;
        // Lượt chỉ đọc gửi đúng lời giao việc: khối ngữ cảnh đòi viết báo cáo, giao việc, dùng skill.
        let (mut prompt, handoff) = if strict_read_only { (user_prompt.clone(), None) } else {
            build_turn_prompt(&thread, &st.config, &cand.cli, &sessions, &recent, &user_prompt)
        };
        if let Some(r) = direct { mention::inject(&mut prompt, &user_prompt, &mention::note("Gọi trực tiếp vai trò", r)); }
        if !carry_text.is_empty() {
            prompt.push_str(&format!("\n\n[Phần đã trả lời trước khi chuyển CLI — hãy tiếp tục hoàn thành phần còn lại, không lặp lại]\n{carry_text}"));
        }
        if let Some(h) = handoff { ch.emit("handoff", json!(h), &run_id); }
        let ctx = gate::sent_hash(&prompt);
        let native_id = sessions.iter().find(|s| s.cli == cand.cli).map(|s| s.native_id.clone());
        let mut spec = RunSpec {
            thread_id: thread.id.clone(), workspace_id: thread.workspace_id.clone(),
            cli: cand.cli.clone(), model: cand.model.clone(), effort: cand.effort.clone(),
            execution_mode: thread.execution_mode.clone(), cwd: cwd.clone(),
            attach_shared_dir: thread.workspace_id.is_some(), native_session_id: native_id,
            thread_title: thread.title.clone(), prompt, ephemeral: false, bwrap_ready: st.bwrap_ready, dispatch_depth: 0,
            internal_token: st.internal_token.clone(), run_id: run_id.clone(), message_id: msg_id.clone(), strict_read_only,
        };
        spec.restrict(thread.is_remote_run);
        if !strict_read_only { save_assigned(&st, Some(&ch), Owner { run_id: &run_id, message_id: &msg_id, worker_id: None }, &cand.cli, &thread).await; }
        worker::save_skills(&st, Some(&ch), Owner { run_id: &run_id, message_id: &msg_id, worker_id: None }, &cand.cli, direct).await;
        let (sig_tx, sig_rx) = mpsc::unbounded_channel::<StreamSignal>();
        let turn = forward::Turn { thread_id: thread.id.clone(), cli: cand.cli.clone(), seq: asst_seq - 1, fresh: spec.native_session_id.is_none(), rotated };
        let fwd = forward::spawn(sig_rx, Arc::clone(&ch), st.db.clone(), turn, run_id.clone(), msg_id.clone());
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
                    persist_finish(&st, &thread.id, &msg_id, &cand.cli, &cand.model, &halted(&ch, out.full_text.clone()), "failed", asst_seq, out.session_id.as_deref(), out.usage, out.context_tokens, &guard_cfg).await;
                    ch.emit("error", json!({ "message_id": msg_id, "code": "rate_limited", "message": reason, "retryable": true }), &run_id);
                    return ch.mark_finished();
                }
                if let Some(err_msg) = out.fatal {
                    persist_finish(&st, &thread.id, &msg_id, &cand.cli, &cand.model, &halted(&ch, out.full_text.clone()), "failed", asst_seq, out.session_id.as_deref(), out.usage, out.context_tokens, &guard_cfg).await;
                    ch.emit("error", json!({ "message_id": msg_id, "code": "cli_error", "message": err_msg, "retryable": false }), &run_id);
                    return ch.mark_finished();
                }
                let status = if out.cancelled { "cancelled" } else { "complete" };
                let mut full_text = if carry_text.is_empty() { out.full_text } else { format!("{carry_text}\n\n{}", out.full_text) };
                if lost { full_text.insert_str(0, store::LOST_NOTE); }
                if out.cancelled { turn_end::append_stopped_workers(&ch, &mut full_text); }
                if status == "complete" {
                    full_text = turn_end::complete_text(&st, &ch, &thread, &cand.cli, &msg_id, &run_id, full_text, snap.as_ref(), &cwd).await;
                }
                let (guard, turns, roll_t) = persist_finish(&st, &thread.id, &msg_id, &cand.cli, &cand.model, &full_text, status, asst_seq, out.session_id.as_deref(), out.usage, out.context_tokens, &guard_cfg).await;
                if let (Some(hash), true) = (ctx, out.session_id.is_some()) {
                    let (tid, cli) = (thread.id.clone(), cand.cli.clone());
                    let _ = st.db.run(move |conn| store::mark_context(conn, &tid, &cli, &hash)).await;
                }
                if status == "complete" { crate::api::integrations::crew_bridge::auto_finish_if_idle(&st, &thread.id).await; }
                ch.emit("done", json!({ "message_id": msg_id, "cli": cand.cli, "model": cand.model, "status": status, "context_guard": guard, "turn_count": turns, "rollover_turns": roll_t }), &run_id);
                return ch.mark_finished();
            }
            Err(err) => {
                if idx + 1 < total && matches!(err, crate::error::AppError::Conflict(_)) {
                    ch.emit("failover", json!({ "from_cli": cand.cli, "from_model": cand.model, "reason": err.to_string(), "cooldown_until": serde_json::Value::Null }), &run_id);
                    continue;
                }
                persist_finish(&st, &thread.id, &msg_id, &cand.cli, &cand.model, &halted(&ch, String::new()), "failed", asst_seq, None, None, None, &guard_cfg).await;
                ch.emit("error", json!({ "message_id": msg_id, "code": err.code(), "message": err.to_string(), "retryable": false }), &run_id);
                return ch.mark_finished();
            }
        }
    }
    ch.mark_finished();
}
