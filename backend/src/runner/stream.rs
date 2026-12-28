//! Active SSE run hub with bounded replay buffer, Last-Event-ID, and Stop cancel.

use crate::error::AppError;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex, Weak};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::{broadcast, watch};

const MAX_REPLAY_EVENTS: usize = 2048;

#[derive(Clone, Debug)]
pub struct SseEnvelope { pub id: u64, pub event: String, pub data: Value }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StopStatus { Stopping, AlreadyDone, NotFound }

pub struct RunChannel {
    thread_id: String,
    buffer: Mutex<VecDeque<SseEnvelope>>,
    next_id: Mutex<u64>,
    tx: broadcast::Sender<SseEnvelope>,
    pub(super) cancel_tx: watch::Sender<bool>,
    pub(super) children: Mutex<Vec<Weak<RunChannel>>>,
    finished: AtomicBool,
    workers: Mutex<Vec<Value>>,
    question: Mutex<Option<Value>>,
}

impl RunChannel {
    pub fn new(thread_id: String) -> Self {
        let (tx, _) = broadcast::channel(512);
        let (cancel_tx, _) = watch::channel(false);
        Self {
            thread_id, buffer: Mutex::new(VecDeque::with_capacity(128)), next_id: Mutex::new(1),
            tx, cancel_tx, finished: AtomicBool::new(false), workers: Mutex::new(Vec::new()), question: Mutex::new(None), children: Mutex::default(),
        }
    }
    pub fn upsert_worker(&self, w: Value) {
        let mut g = self.workers.lock().unwrap_or_else(|e| e.into_inner());
        let wid = w.get("worker_id").and_then(Value::as_str).unwrap_or("");
        if let Some(slot) = g.iter_mut().find(|x| x.get("worker_id").and_then(Value::as_str) == Some(wid)) { *slot = w; }
        else { g.push(w); }
    }
    pub fn append_worker_delta(&self, wid: &str, thinking: bool, delta: &str) {
        let mut g = self.workers.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(slot) = g.iter_mut().find(|x| x.get("worker_id").and_then(Value::as_str) == Some(wid)) {
            let key = if thinking { "thinking" } else { "text" };
            let cur = slot.get(key).and_then(Value::as_str).unwrap_or("");
            slot[key] = Value::String(format!("{cur}{delta}"));
        }
    }
    pub fn snapshot_workers(&self) -> Vec<Value> { self.workers.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    pub fn set_question(&self, q: Value) { *self.question.lock().unwrap_or_else(|e| e.into_inner()) = Some(q); }
    pub fn take_question(&self) -> Option<Value> { self.question.lock().unwrap_or_else(|e| e.into_inner()).take() }
    pub fn is_finished(&self) -> bool { self.finished.load(Ordering::SeqCst) }

    pub fn emit(&self, event: &str, mut data: Value, run_id: &str) {
        if let Some(obj) = data.as_object_mut() {
            obj.insert("run_id".into(), Value::String(run_id.to_string()));
            // Giờ máy chủ, để nối lại luồng (phát lại sự kiện cũ) vẫn tính đúng thời gian chạy công cụ.
            if event == "tool" { obj.insert("at".into(), Value::from(now_ms())); }
        }
        let id = {
            let mut g = self.next_id.lock().unwrap_or_else(|e| e.into_inner());
            let cur = *g;
            *g += 1;
            cur
        };
        let env = SseEnvelope { id, event: event.to_string(), data };
        {
            let mut buf = self.buffer.lock().unwrap_or_else(|e| e.into_inner());
            if buf.len() >= MAX_REPLAY_EVENTS {
                buf.pop_front();
            }
            buf.push_back(env.clone());
        }
        let _ = self.tx.send(env);
    }

    pub fn mark_finished(&self) {
        self.finished.store(true, Ordering::SeqCst);
    }
}

fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

#[derive(Default)]
pub struct RunHub {
    runs: Mutex<HashMap<String, Arc<RunChannel>>>,
}

impl RunHub {
    pub fn create(&self, run_id: &str, thread_id: &str) -> Arc<RunChannel> {
        let ch = Arc::new(RunChannel::new(thread_id.to_string()));
        let mut guard = self.runs.lock().unwrap_or_else(|e| e.into_inner());
        if guard.len() > 200 {
            guard.retain(|_, v| !v.finished.load(Ordering::SeqCst));
        }
        guard.insert(run_id.to_string(), Arc::clone(&ch));
        ch
    }

    /// Còn lượt hoặc worker nào chưa xong.
    pub fn any_active(&self) -> bool {
        self.runs.lock().unwrap_or_else(|e| e.into_inner()).values().any(|c| !c.is_finished())
    }

    pub fn get(&self, run_id: &str) -> Option<Arc<RunChannel>> {
        self.runs.lock().unwrap_or_else(|e| e.into_inner()).get(run_id).cloned()
    }

    pub fn subscribe(
        &self,
        thread_id: &str,
        run_id: &str,
        last_event_id: Option<u64>,
    ) -> Result<(Vec<SseEnvelope>, broadcast::Receiver<SseEnvelope>, bool), AppError> {
        let ch = self.get(run_id).ok_or_else(|| AppError::NotFound("Không tìm thấy luồng SSE.".into()))?;
        if ch.thread_id != thread_id {
            return Err(AppError::NotFound("run_id không thuộc Thread này.".into()));
        }
        let rx = ch.tx.subscribe();
        let buf = ch.buffer.lock().unwrap_or_else(|e| e.into_inner());
        let replay = if let Some(last) = last_event_id {
            if let Some(first) = buf.front() {
                if last + 1 < first.id {
                    return Err(AppError::Gone("Last-Event-ID đã quá bộ đệm replay.".into()));
                }
            }
            buf.iter().filter(|e| e.id > last).cloned().collect()
        } else {
            buf.iter().cloned().collect()
        };
        Ok((replay, rx, ch.finished.load(Ordering::SeqCst)))
    }

    pub fn stop(&self, thread_id: &str, run_id: &str) -> StopStatus {
        let Some(ch) = self.get(run_id) else { return StopStatus::NotFound; };
        if ch.thread_id != thread_id {
            return StopStatus::NotFound;
        }
        if ch.finished.load(Ordering::SeqCst) {
            return StopStatus::AlreadyDone;
        }
        ch.cancel();
        StopStatus::Stopping
    }
}
