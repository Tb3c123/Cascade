//! Sổ việc `delegate_to_cli` trong bộ nhớ: mọi job (đồng bộ lẫn song song) và hạn mức worker.
use super::delegate_scope::ScopeLocks;
use crate::auth::random_hex;
use crate::error::AppError;
use crate::runner::stream::RunChannel;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{watch, OwnedSemaphorePermit, Semaphore};

/// Trần worker chạy cùng lúc: toàn máy và mỗi CLI.
const MAX_WORKERS: usize = 3;
const MAX_PER_CLI: usize = 2;
const KEEP: Duration = Duration::from_secs(3600);
pub const LOST_JOB: &str = "job không còn, máy chủ đã khởi động lại";

pub struct Job {
    pub id: String,
    pub worker_id: String,
    pub thread_id: String,
    /// Run con của riêng job: Dừng lượt Lead và `delegate/cancel` đều đi qua đây.
    pub channel: Arc<RunChannel>,
    /// `None` khi còn xếp hàng hoặc đang chạy.
    pub done: watch::Sender<Option<Value>>,
    created: Instant,
}

/// Chỗ chạy đang giữ; bỏ đi là trả lại.
pub type Slot = (OwnedSemaphorePermit, OwnedSemaphorePermit);

pub struct DelegateJobs {
    jobs: Mutex<HashMap<String, Arc<Job>>>,
    total: Arc<Semaphore>,
    per_cli: Mutex<HashMap<String, Arc<Semaphore>>>,
    pub(super) scopes: Arc<ScopeLocks>,
}

impl Default for DelegateJobs {
    fn default() -> Self {
        Self { jobs: Mutex::default(), total: Arc::new(Semaphore::new(MAX_WORKERS)), per_cli: Mutex::default(), scopes: Arc::default() }
    }
}

impl DelegateJobs {
    /// ID ngẫu nhiên: khởi động lại máy chủ không làm ID cũ trỏ nhầm sang job mới.
    pub(super) fn create(&self, thread_id: &str) -> Result<Arc<Job>, AppError> {
        Ok(Arc::new(Job {
            id: format!("job_{}", random_hex::<8>()?),
            worker_id: format!("w-{}", random_hex::<6>()?),
            thread_id: thread_id.to_string(),
            channel: Arc::new(RunChannel::new(thread_id.to_string())),
            done: watch::channel(None).0,
            created: Instant::now(),
        }))
    }

    /// Ghi job vào sổ, tiện thể dọn job đã xong và cũ hơn 1 giờ.
    pub(super) fn register(&self, job: Arc<Job>) {
        let mut jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
        jobs.retain(|_, j| j.created.elapsed() < KEEP || j.done.borrow().is_none());
        jobs.insert(job.id.clone(), job);
    }

    /// Chỉ trả job của đúng Thread đã tạo nó.
    pub(super) fn get(&self, job_id: &str, thread_id: &str) -> Option<Arc<Job>> {
        let jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
        jobs.get(job_id).filter(|j| j.thread_id == thread_id).cloned()
    }

    pub(super) fn by_worker(&self, worker_id: &str, thread_id: &str) -> Option<Arc<Job>> {
        let jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
        jobs.values().find(|j| j.worker_id == worker_id && j.thread_id == thread_id).cloned()
    }

    /// Xếp hàng chờ chỗ chạy; `None` nếu bị Dừng trong lúc chờ.
    pub(super) async fn acquire(&self, cli: &str, channel: &RunChannel) -> Option<Slot> {
        let own = self.per_cli.lock().unwrap_or_else(|e| e.into_inner())
            .entry(cli.to_string()).or_insert_with(|| Arc::new(Semaphore::new(MAX_PER_CLI))).clone();
        let total = self.total.clone();
        let mut cancel = channel.cancel_rx();
        // Lấy chỗ theo CLI trước để job đang chờ CLI bận không chiếm chỗ của toàn máy.
        tokio::select! {
            biased;
            _ = async { cancel.wait_for(|&v| v).await.is_ok() } => None,
            slot = async { Some((own.acquire_owned().await.ok()?, total.acquire_owned().await.ok()?)) } => slot,
        }
    }
}
