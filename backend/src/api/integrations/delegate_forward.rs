//! Chuyển tiếp luồng của worker ephemeral sang thẻ worker trên run của phiên gọi.
use super::{crew_bridge::LiveSeat, delegate::DelegateReq};
use crate::runner::process::StreamSignal;
use crate::runner::stream::RunChannel;
use serde_json::json;
use std::sync::Arc;
use tokio::sync::mpsc;

/// Trả về `(thinking, text)` đã gom được khi CLI đóng luồng.
pub fn spawn(
    mut rx: mpsc::UnboundedReceiver<StreamSignal>,
    ch: Option<Arc<RunChannel>>,
    req: &DelegateReq,
    worker_id: &str,
    mut live: LiveSeat,
) -> tokio::task::JoinHandle<(String, String)> {
    let (mid, wid, cli, role, rid) = (req.message_id.clone(), worker_id.to_string(), req.cli.clone(), req.role.clone(), req.run_id.clone());
    tokio::spawn(async move {
        let (mut think_acc, mut text_acc) = (String::new(), String::new());
        while let Some(sig) = rx.recv().await {
            let (is_think, delta) = match sig {
                StreamSignal::Token(t) => (false, t),
                StreamSignal::Thinking(t) => (true, t),
                StreamSignal::Tool { name, summary, .. } => (true, format!("\n[tool: {name}] {summary}\n")),
                _ => continue,
            };
            if is_think { think_acc.push_str(&delta) } else { text_acc.push_str(&delta) }
            if is_think { live.tick(&think_acc).await; }
            if let Some(c) = &ch {
                c.append_worker_delta(&wid, is_think, &delta);
                let ph = if is_think { "thinking" } else { "token" };
                c.emit("worker", json!({"message_id": mid, "worker_id": wid, "cli": cli, "role": role, "phase": ph, "text": delta}), &rid);
            }
        }
        (think_acc, text_acc)
    })
}
