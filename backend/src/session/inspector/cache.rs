//! Kết quả đo `/context` trong bộ nhớ: mỗi khóa chỉ có một lượt đo tại một thời điểm, cả máy tối đa hai.

use super::parse::Measured;
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;

const MAX: usize = 64;
const TTL: Duration = Duration::from_secs(15 * 60);
const TTL_ERROR: Duration = Duration::from_secs(30);

/// Phiên đi thêm lượt, đổi model hay đổi cấu hình thì khóa khác, nên số cũ tự hết dùng.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub thread_id: String,
    pub cli: String,
    pub native_id: String,
    pub turn_count: i64,
    pub ctx_tokens: Option<i64>,
    pub model: String,
    pub config_hash: String,
}

#[derive(Clone, Debug)]
pub struct Entry { done: Instant, pub at: i64, pub out: Result<Arc<Measured>, String> }

impl Entry {
    fn fresh(&self) -> bool { self.done.elapsed() < if self.out.is_ok() { TTL } else { TTL_ERROR } }
}

#[derive(Default)]
struct Slot { gate: tokio::sync::Mutex<()>, value: Mutex<Option<Entry>> }

impl Slot {
    fn peek(&self) -> Option<Entry> { lock(&self.value).clone().filter(Entry::fresh) }
}

pub struct MeasureCache { slots: Mutex<HashMap<Key, Arc<Slot>>>, permits: Semaphore }

impl Default for MeasureCache {
    fn default() -> Self { Self { slots: Mutex::default(), permits: Semaphore::new(2) } }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

impl MeasureCache {
    fn slot(&self, key: &Key) -> Arc<Slot> {
        let mut slots = lock(&self.slots);
        if !slots.contains_key(key) && slots.len() >= MAX { evict(&mut slots); }
        Arc::clone(slots.entry(key.clone()).or_default())
    }

    /// `(kết quả còn hạn, đang đo)`; không chờ và không tạo mục mới.
    pub fn peek(&self, key: &Key) -> (Option<Entry>, bool) {
        let Some(slot) = lock(&self.slots).get(key).cloned() else { return (None, false) };
        let busy = slot.gate.try_lock().is_err();
        (slot.peek(), busy)
    }

    /// Trả số còn hạn, hoặc chạy `work` rồi lưu. Người đến sau chờ kết quả của lượt đang đo, kể cả khi `force`.
    /// `work` trả `None` là chưa đo được lúc này: không lưu gì.
    pub async fn run<F, Fut>(&self, key: &Key, force: bool, work: F) -> Option<Entry>
    where F: FnOnce() -> Fut, Fut: Future<Output = Option<Result<Measured, String>>> {
        let asked = Instant::now();
        let slot = self.slot(key);
        let _one = slot.gate.lock().await;
        if let Some(e) = slot.peek().filter(|e| !force || e.done >= asked) { return Some(e); }
        let _permit = self.permits.acquire().await.ok()?;
        let out = work().await?.map(Arc::new);
        let entry = Entry { done: Instant::now(), at: crate::auth::unix_now(), out };
        *lock(&slot.value) = Some(entry.clone());
        Some(entry)
    }

    /// Bỏ mọi số đo của phiên này, kể cả lượt đang đo dở (kết quả của nó sẽ không ai đọc lại).
    pub fn forget(&self, thread_id: &str, cli: &str) {
        lock(&self.slots).retain(|k, _| k.thread_id != thread_id || k.cli != cli);
    }

    pub fn len(&self) -> usize { lock(&self.slots).len() }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
}

/// Bỏ mục hết hạn; vẫn đầy thì bỏ mục cũ nhất. Mục đang có người dùng thì giữ.
fn evict(slots: &mut HashMap<Key, Arc<Slot>>) {
    slots.retain(|_, s| Arc::strong_count(s) > 1 || s.peek().is_some());
    if slots.len() < MAX { return; }
    let oldest = slots.iter().filter(|(_, s)| Arc::strong_count(s) == 1)
        .min_by_key(|(_, s)| lock(&s.value).as_ref().map(|e| e.done)).map(|(k, _)| k.clone());
    if let Some(k) = oldest { slots.remove(&k); }
}

#[cfg(test)]
#[path = "cache_tests.rs"]
mod tests;
