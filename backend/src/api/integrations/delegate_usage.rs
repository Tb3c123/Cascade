//! Ghi token/chi phí của worker `delegate_to_cli` vào `cli_usage_events`.
use super::delegate::DelegateReq;
use crate::auth::unix_now;
use crate::db::usage_repo::{record_usage_event, UsageEventInput};
use crate::error::AppError;
use crate::state::AppState;

/// Gắn vào tin của người giao để Bàn tròn gốc cộng đúng; không có thì dùng `own_mid` (tin của Thread đích).
pub(super) async fn record(
    st: &AppState, req: &DelegateReq, worker_id: &str, (cli, model): (&str, &str),
    own_mid: Option<&str>, usage: Option<(i64, i64, i64)>,
) {
    let Some((input_tokens, output_tokens, cost_micro_usd)) = usage else { return };
    let now = unix_now();
    // `worker_id` đếm lại từ 1 mỗi lần khởi động, nên thiếu run_id thì ghép thời điểm để khóa không trùng.
    let key = if req.run_id.is_empty() { format!("{now}:{worker_id}") } else { format!("{}:{worker_id}", req.run_id) };
    let mids: Vec<String> = [Some(req.message_id.as_str()), own_mid].into_iter().flatten()
        .filter(|m| !m.is_empty()).map(str::to_string).collect();
    let (cli, model) = (cli.to_string(), model.to_string());
    let saved = st.db.run(move |conn| {
        // Tin không tồn tại sẽ vướng khóa ngoại và làm mất usage: chỉ gắn tin có thật.
        let mut message_id = None;
        for mid in &mids {
            let found: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM messages WHERE id = ?1)", [mid], |r| r.get(0))
                .map_err(|e| AppError::Internal(format!("delegate usage message: {e}")))?;
            if found {
                message_id = Some(mid.as_str());
                break;
            }
        }
        record_usage_event(conn, &UsageEventInput {
            cli: &cli, model: &model, source: "stream", source_key: &key, message_id,
            observed_at: now, input_tokens, output_tokens, cost_micro_usd,
        })
    }).await;
    if let Err(err) = saved {
        tracing::warn!(worker_id, "delegate usage not recorded: {err}");
    }
}
