//! Shared Axum application state holding config, SQLite pool, caches, and hubs.

use crate::config::AppConfig;
use crate::db::Db;
use crate::quota::collector::QuotaCollector;
use crate::runner::stream::RunHub;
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
    pub internal_token: String,
}

impl AppState {
    pub fn new(config: AppConfig, db: Db) -> Self {
        let bwrap_ready = probe_bwrap();
        Self {
            config: Arc::new(config),
            db,
            models: Arc::new(RwLock::new(ModelCache::default())),
            runs: Arc::new(RunHub::default()),
            quota: Arc::new(QuotaCollector::new()),
            bwrap_ready,
            internal_token: crate::auth::random_hex::<16>().unwrap_or_else(|_| "omnichat-internal".into()),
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
