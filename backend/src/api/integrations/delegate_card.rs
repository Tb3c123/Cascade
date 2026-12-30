//! Thẻ worker trên lượt của phiên gọi: phát sự kiện, giữ trong run và lưu vào tin nếu lượt đã đóng.
use super::delegate::DelegateReq;
use crate::auth::unix_now;
use crate::db::worker_repo;
use crate::runner::{stream::RunChannel, workers::TIMING};
use crate::state::AppState;
use serde_json::{json, Value};
use std::sync::Arc;

pub(super) fn card(req: &DelegateReq, worker_id: &str, status: &str, thinking: &str, text: &str) -> Value {
    // Giao diện bỏ thẻ đã lưu có `cli` lạ, nên `auto` tạm ghi `claude` tới khi router chọn xong.
    let cli = if matches!(req.cli.as_str(), "agy" | "claude" | "codex") { req.cli.as_str() } else { "claude" };
    let mut card = json!({"worker_id": worker_id, "cli": cli, "role": req.role, "prompt": req.prompt, "model": req.model,
        "status": status, "thinking": thinking, "text": text});
    // Thẻ mở ra khi còn xếp hàng; `begin` mới bật đồng hồ.
    if status == "running" { card["queued"] = json!(true); }
    card
}

/// Worker đã có chỗ chạy: hết xếp hàng và bắt đầu tính giờ.
pub(super) fn begin(req: &DelegateReq, ch: &Option<Arc<RunChannel>>, worker_id: &str) {
    let Some(c) = ch else { return };
    let now = unix_now();
    let fields = json!({"queued": false, "started_at": now, "last_event_at": now});
    c.patch_worker(worker_id, &fields);
    if let Some(card) = c.running_worker(worker_id) { emit(c, (&req.run_id, &req.message_id), &card, "started", Value::Null); }
}

/// Sự kiện `worker` kèm các mốc giờ có trên thẻ.
pub(super) fn emit(c: &RunChannel, (run_id, message_id): (&str, &str), card: &Value, phase: &str, text: Value) {
    let mut data = json!({"message_id": message_id, "worker_id": card["worker_id"], "cli": card["cli"],
        "role": card["role"], "model": card["model"], "phase": phase, "text": text});
    for key in TIMING {
        if let Some(v) = card.get(key) { data[key] = v.clone(); }
    }
    c.emit("worker", data, run_id);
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
    let Some(status) = card["status"].as_str().map(str::to_string) else { return };
    let phase = if status == "running" { "started" } else { status.as_str() };
    let text = match phase {
        "started" => card["prompt"].clone(),
        "error" => card["text"].clone(),
        _ => Value::Null,
    };
    let card = c.upsert_worker(card);
    emit(c, (run_id, message_id), &card, phase, text);
    if (c.is_finished() || c.is_cancelled()) && !message_id.is_empty() {
        let mid = message_id.to_string();
        let _ = st.db.run(move |conn| worker_repo::upsert_message_worker(conn, &mid, &card)).await;
    }
}
