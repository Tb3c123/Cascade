//! Thẻ worker gắn trên lượt của Lead: trạng thái, chữ đã gom và các mốc giờ.
use super::stream::{RunChannel, RunHub};
use crate::auth::unix_now;
use serde_json::{json, Value};

/// Trường mốc giờ tùy chọn của thẻ; thẻ cũ không có thì giao diện bỏ qua.
pub const TIMING: [&str; 6] = ["started_at", "ended_at", "step", "step_started_at", "last_event_at", "queued"];

fn is(card: &Value, worker_id: &str) -> bool { card["worker_id"].as_str() == Some(worker_id) }

/// Chốt mốc giờ của thẻ đã dừng; không ghi đè giờ kết thúc đã có.
pub fn close_timing(card: &mut Value, at: Option<i64>) {
    if let (None, Some(at)) = (card["ended_at"].as_i64(), at) { card["ended_at"] = json!(at); }
    if card.get("step").is_some() { card["step"] = Value::Null; card["step_started_at"] = Value::Null; }
    if card.get("queued").is_some() { card["queued"] = json!(false); }
}

impl RunChannel {
    /// Thay thẻ cùng `worker_id`, giữ mốc giờ mà thẻ mới không nhắc tới; trả về thẻ đã ghép.
    pub fn upsert_worker(&self, mut w: Value) -> Value {
        let mut g = self.workers.lock().unwrap_or_else(|e| e.into_inner());
        let slot = g.iter().position(|x| is(x, w["worker_id"].as_str().unwrap_or("")));
        if let Some(old) = slot.map(|i| &g[i]) {
            for key in TIMING {
                if let (None, Some(v)) = (w.get(key), old.get(key)) { w[key] = v.clone(); }
            }
        }
        if w["status"] != "running" { close_timing(&mut w, Some(unix_now())); }
        match slot { Some(i) => g[i] = w.clone(), None => g.push(w.clone()) }
        w
    }

    /// Ghi thêm vài trường vào thẻ còn `running`. Gọi theo từng token nên không chép cả thẻ ra ngoài.
    pub fn patch_worker(&self, wid: &str, fields: &Value) {
        let mut g = self.workers.lock().unwrap_or_else(|e| e.into_inner());
        let Some(slot) = g.iter_mut().find(|x| is(x, wid) && x["status"] == "running") else { return };
        for (k, v) in fields.as_object().into_iter().flatten() { slot[k] = v.clone(); }
    }

    pub fn running_worker(&self, wid: &str) -> Option<Value> { self.running_workers().into_iter().find(|w| is(w, wid)) }

    pub fn append_worker_delta(&self, wid: &str, thinking: bool, delta: &str) {
        let mut g = self.workers.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(slot) = g.iter_mut().find(|x| is(x, wid)) {
            let key = if thinking { "thinking" } else { "text" };
            let cur = slot.get(key).and_then(Value::as_str).unwrap_or("");
            slot[key] = Value::String(format!("{cur}{delta}"));
        }
    }

    pub fn snapshot_workers(&self) -> Vec<Value> { self.workers.lock().unwrap_or_else(|e| e.into_inner()).clone() }

    /// Worker còn sống (gồm cả đang xếp hàng), đủ mọi trường mốc giờ và bỏ phần chữ dài.
    pub fn running_workers(&self) -> Vec<Value> {
        let g = self.workers.lock().unwrap_or_else(|e| e.into_inner());
        g.iter().filter(|w| w["status"] == "running").map(without_text).collect()
    }
}

fn without_text(card: &Value) -> Value {
    let mut out: serde_json::Map<String, Value> = card.as_object().into_iter().flatten()
        .filter(|(k, _)| !matches!(k.as_str(), "thinking" | "text")).map(|(k, v)| (k.clone(), v.clone())).collect();
    for key in TIMING { out.entry(key).or_insert(Value::Null); }
    Value::Object(out)
}

impl RunHub {
    /// Đẩy sự kiện tới mọi lượt đang chạy của một Thread.
    pub fn emit_to_thread(&self, thread_id: &str, event: &str, data: Value) {
        for (run_id, ch) in self.all() {
            if ch.thread_id() == thread_id && !ch.is_finished() { ch.emit(event, data.clone(), &run_id); }
        }
    }
}
