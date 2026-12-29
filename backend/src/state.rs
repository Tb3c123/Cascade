//! Shared Axum application state holding config, SQLite pool, caches, and hubs.

use crate::api::integrations::delegate_jobs::DelegateJobs;
use crate::auth::flows::AuthFlows;
use crate::config::AppConfig;
use crate::db::Db;
use crate::rooms::clone::CloneJobs;
use crate::session::{inspector::cache::MeasureCache, locks::RolloverLocks};
use crate::quota::collector::QuotaCollector;
use crate::rooms::RoomHub;
use crate::runner::stream::RunHub;
use crate::scheduler::RunningSchedules;
use crate::workspace::models::ModelCache;
use std::process::Command;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: Db,
    pub models: Arc<RwLock<ModelCache>>,
    pub runs: Arc<RunHub>,
    pub quota: Arc<QuotaCollector>,
    pub bwrap_ready: bool,
    pub rollovers: RolloverLocks,
    pub schedules: RunningSchedules,
    pub internal_token: String,
    pub auth_flows: Arc<AuthFlows>,
    pub rooms: Arc<RoomHub>,
    pub delegates: Arc<DelegateJobs>,
    pub clones: Arc<CloneJobs>,
    /// Kết quả đo `/context`, chỉ giữ trong bộ nhớ.
    pub inspector: Arc<MeasureCache>,
}

impl AppState {
    pub fn new(config: AppConfig, db: Db) -> Self {
        let bwrap_ready = probe_bwrap();
        let internal_token = crate::auth::random_hex::<16>().unwrap_or_else(|_| "cascade-internal".into());
        let _ = std::fs::create_dir_all(&config.data_dir);
        let _ = std::fs::write(config.data_dir.join("internal_token"), &internal_token);
        Self {
            config: Arc::new(config),
            db,
            models: Arc::new(RwLock::new(ModelCache::default())),
            runs: Arc::new(RunHub::default()),
            quota: Arc::new(QuotaCollector::new()),
            bwrap_ready,
            rollovers: RolloverLocks::default(),
            schedules: RunningSchedules::default(),
            internal_token,
            auth_flows: Arc::new(AuthFlows::new()),
            rooms: Arc::new(RoomHub::default()),
            delegates: Arc::default(),
            clones: Arc::default(),
            inspector: Arc::default(),
        }
    }
}

pub fn probe_bwrap() -> bool {
    Command::new("bwrap")
        .args(["--ro-bind", "/", "/", "true"])
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}
