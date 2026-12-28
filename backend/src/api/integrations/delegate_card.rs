//! Thẻ worker trên lượt của phiên gọi: phát sự kiện, giữ trong run và lưu vào tin nếu lượt đã đóng.
use super::delegate::DelegateReq;
use crate::db::worker_repo;
use crate::runner::stream::RunChannel;
use crate::state::AppState;
use serde_json::{json, Value};
use std::sync::Arc;

pub(super) fn card(req: &DelegateReq, worker_id: &str, status: &str, thinking: &str, text: &str) -> Value {
    // Giao diện bỏ thẻ đã lưu có `cli` lạ, nên `auto` tạm ghi `claude` tới khi router chọn xong.
    let cli = if matches!(req.cli.as_str(), "agy" | "claude" | "codex") { req.cli.as_str() } else { "claude" };
    json!({"worker_id": worker_id, "cli": cli, "role": req.role, "prompt": req.prompt, "model": req.model,
        "status": status, "thinking": thinking, "text": text})
}

/// `status` của thẻ quyết định sự kiện: `running` phát `started` kèm prompt, `error` kèm nội dung lỗi.
pub(super) async fn publish(st: &AppState, req: &DelegateReq, ch: &Option<Arc<RunChannel>>, card: Value) {
    send(st, (&req.run_id, &req.message_id), ch, card).await;
}

/// Đóng thẻ còn `running` khi job trả lỗi hoặc panic giữa chừng.
pub(super) async fn close_failed(st: &AppState, ids: (&str, &str), ch: &Option<Arc<RunChannel>>, meta: Value, error: &str) {
    let Some(c) = ch else { return };
    let open = c.snapshot_workers().into_iter()
        .find(|w| w["worker_id"] == meta["worker_id"] && w["status"] == "running");
    if let Some(mut w) = open {
        w["status"] = json!("error");
        w["text"] = json!(error);
        send(st, ids, ch, w).await;
    }
}

async fn send(st: &AppState, (run_id, message_id): (&str, &str), ch: &Option<Arc<RunChannel>>, card: Value) {
    let Some(c) = ch else { return };
    let phase = match card["status"].as_str() {
        Some("running") => "started",
        Some(other) => other,
        None => return,
    };
    let text = match phase {
        "started" => card["prompt"].clone(),
        "error" => card["text"].clone(),
        _ => Value::Null,
    };
    c.emit("worker", json!({"message_id": message_id, "worker_id": card["worker_id"], "cli": card["cli"],
        "role": card["role"], "model": card["model"], "phase": phase, "text": text}), run_id);
    c.upsert_worker(card.clone());
    if (c.is_finished() || c.is_cancelled()) && !message_id.is_empty() {
        let mid = message_id.to_string();
        let _ = st.db.run(move |conn| worker_repo::upsert_message_worker(conn, &mid, &card)).await;
    }
}
