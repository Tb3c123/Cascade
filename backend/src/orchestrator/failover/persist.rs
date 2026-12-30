//! Ghi kết thúc lượt: tin trả lời, quota đã dùng và tiến độ phiên CLI.
use crate::auth::unix_now;
use crate::db::{run_repo, usage_repo};
use crate::orchestrator::turn_end;
use crate::runner::stream::RunChannel;
use crate::session::{context_size::{self, ContextGuardConfig}, store};
use crate::state::AppState;

/// Thoát vì lỗi: dừng worker con để không chạy ngầm, giữ thẻ worker (ghi là đã dừng) trong tin trả lời.
pub(super) fn halted(ch: &RunChannel, mut text: String) -> String {
    ch.cancel();
    turn_end::append_stopped_workers(ch, &mut text);
    text
}
#[allow(clippy::too_many_arguments)]
pub(super) async fn persist_finish(
    st: &AppState, tid: &str, mid: &str, cli: &str, model: &str, text: &str, status: &str, asst_seq: i64,
    sid: Option<&str>, usage: Option<(i64, i64, i64)>, ctx_tokens: Option<i64>, gcfg: &ContextGuardConfig,
) -> (String, i64, i64) {
    let (mid_s, cli_s, mod_s, txt_s, st_s, tid_s, rid_s) = (mid.to_string(), cli.to_string(), model.to_string(), text.to_string(), status.to_string(), tid.to_string(), format!("{mid}-{asst_seq}"));
    let sid_o = sid.map(str::to_string);
    let (add_b, roll_t, gcfg) = (text.len() as i64, i64::from(gcfg.rollover_turns), gcfg.clone());
    let done = st.db.run(move |conn| {
        let now = unix_now();
        run_repo::finish_assistant_message(conn, &mid_s, &cli_s, &txt_s, &st_s, now)?;
        let _ = crate::db::rooms::notifications::run_end(conn, &tid_s, &mid_s, &st_s);
        if let Some((in_t, out_t, micro)) = usage {
            usage_repo::record_usage_event(conn, &usage_repo::UsageEventInput {
                cli: &cli_s, model: &mod_s, source: "stream", source_key: &rid_s, message_id: Some(&mid_s),
                observed_at: now, input_tokens: in_t, output_tokens: out_t, cost_micro_usd: micro,
            })?;
        }
        if let Some(native_id) = sid_o {
            let turns = run_repo::upsert_session_progress(conn, &tid_s, &cli_s, &native_id, asst_seq, add_b, now)?;
            store::record_context_size(conn, &tid_s, &cli_s, ctx_tokens)?;
            return Ok((context_size::verdict(turns, &gcfg).into(), turns, roll_t));
        }
        Ok(("none".into(), 0, roll_t))
    }).await.unwrap_or_else(|_| ("none".into(), 0, roll_t));
    crate::factory::interrupt_thread(st, tid).await;
    done
}
