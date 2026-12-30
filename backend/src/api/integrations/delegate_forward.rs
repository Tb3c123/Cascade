//! Chuyển tiếp luồng của worker ephemeral sang thẻ worker trên run của phiên gọi.
use super::{crew_bridge::LiveSeat, delegate::DelegateReq, delegate_card};
use crate::auth::unix_now;
use crate::db::Db;
use crate::runner::{process::StreamSignal, stream::RunChannel, Activity};
use crate::skills::record::{save, Owner};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::{timeout_at, Instant};

const FLUSH: Duration = Duration::from_millis(100);

/// Gộp delta ~100ms: nhiều worker song song không đẩy trôi bộ đệm replay của lượt Lead (lỗi 410).
pub(super) struct Batch {
    ch: Option<Arc<RunChannel>>,
    db: Db,
    clock: Activity,
    ids: [String; 5],
    pending: String,
    thinking: bool,
    since: Instant,
}

impl Batch {
    pub(super) fn new(ch: Option<Arc<RunChannel>>, db: Db, req: &DelegateReq, worker_id: &str, cli: &str) -> Self {
        let ids = [req.message_id.clone(), worker_id.into(), cli.into(), req.role.clone(), req.run_id.clone()];
        Self { ch, db, clock: Activity::new(unix_now()), ids, pending: String::new(), thinking: false, since: Instant::now() }
    }

    /// Đổi loại (suy nghĩ ↔ trả lời) thì đẩy phần cũ trước để giữ đúng thứ tự.
    pub(super) fn push(&mut self, thinking: bool, delta: &str) {
        if self.thinking != thinking {
            self.flush();
            self.thinking = thinking;
        }
        if self.pending.is_empty() {
            self.since = Instant::now();
        }
        self.pending.push_str(delta);
        if self.since.elapsed() >= FLUSH {
            self.flush();
        }
    }

    pub(super) fn flush(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        let delta = std::mem::take(&mut self.pending);
        let Some(c) = &self.ch else { return };
        let [mid, wid, cli, role, rid] = &self.ids;
        c.append_worker_delta(wid, self.thinking, &delta);
        let phase = if self.thinking { "thinking" } else { "token" };
        c.emit("worker", json!({"message_id": mid, "worker_id": wid, "cli": cli, "role": role, "phase": phase, "text": delta}), rid);
    }

    /// Nhận tín hiệu kế tiếp, cập nhật đồng hồ của thẻ và ghi skill worker vừa mở.
    pub(super) async fn recv(&mut self, rx: &mut mpsc::UnboundedReceiver<StreamSignal>) -> Option<StreamSignal> {
        let sig = self.next(rx).await?;
        let changed = self.clock.observe(&sig, unix_now());
        if changed { self.flush(); }
        let [mid, wid, _, _, rid] = &self.ids;
        if let StreamSignal::Skill(hit) = &sig {
            save(&self.db, self.ch.as_deref(), Owner { run_id: rid, message_id: mid, worker_id: Some(wid) }, "read", hit).await;
        }
        if let Some(c) = &self.ch {
            c.patch_worker(wid, &self.clock.fields());
            if let Some(card) = changed.then(|| c.running_worker(wid)).flatten() { delegate_card::emit(c, (rid, mid), &card, "step", Value::Null); }
        }
        Some(sig)
    }

    /// Im quá 100ms thì đẩy phần đang gộp.
    async fn next(&mut self, rx: &mut mpsc::UnboundedReceiver<StreamSignal>) -> Option<StreamSignal> {
        while !self.pending.is_empty() {
            match timeout_at(self.since + FLUSH, rx.recv()).await {
                Ok(signal) => return signal,
                Err(_) => self.flush(),
            }
        }
        rx.recv().await
    }
}

/// Trả về `(thinking, text)` đã gom được khi CLI đóng luồng.
pub fn spawn(
    mut rx: mpsc::UnboundedReceiver<StreamSignal>,
    ch: Option<Arc<RunChannel>>,
    db: Db,
    req: &DelegateReq,
    worker_id: &str,
    mut live: LiveSeat,
) -> tokio::task::JoinHandle<(String, String)> {
    let mut batch = Batch::new(ch, db, req, worker_id, &req.cli);
    tokio::spawn(async move {
        let (mut think_acc, mut text_acc) = (String::new(), String::new());
        while let Some(sig) = batch.recv(&mut rx).await {
            let (is_think, delta) = match sig {
                StreamSignal::Token(t) => (false, t),
                StreamSignal::Thinking(t) => (true, t),
                // Claude báo kết quả công cụ không kèm tên: không có gì để in.
                StreamSignal::Tool { name, summary, .. } if !name.is_empty() => (true, format!("\n[tool: {name}] {summary}\n")),
                _ => continue,
            };
            if is_think { think_acc.push_str(&delta) } else { text_acc.push_str(&delta) }
            if is_think { live.tick(&think_acc).await; }
            batch.push(is_think, &delta);
        }
        batch.flush();
        (think_acc, text_acc)
    })
}
