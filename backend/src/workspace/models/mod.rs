//! Danh mục model sống của 3 CLI: `agy models`, quét bản cài Claude Code, `models_cache.json` của codex.
//! Tự quét lại ở nền mỗi 6 giờ và ngay khi một CLI được cập nhật; `stale` báo model đã bị bỏ.
mod agy;
pub mod cache;
pub mod claude;
pub mod codex;
pub mod stale;

use crate::auth::unix_now;
use crate::config::AppConfig;
use serde::Serialize;
use std::{sync::Arc, time::Duration};
use tokio::sync::RwLock;

pub use agy::{group_agy_models, parse_agy_models};
pub use cache::ModelCache;
use cache::Plan;

/// Chu kỳ quét nền: đủ để bắt model mới trong ngày mà không chạy `agy models` liên tục.
const REFRESH_EVERY: Duration = Duration::from_secs(6 * 3600);

#[derive(Clone, Debug, Serialize)]
pub struct ModelItem {
    pub id: String,
    pub label: String,
    pub pool: String,
    pub heavy: bool,
    pub efforts: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ModelCatalog {
    pub fetched_at: i64,
    pub agy: Vec<ModelItem>,
    pub claude: Vec<ModelItem>,
    pub codex: Vec<ModelItem>,
}

pub async fn get_models(cache: &Arc<RwLock<ModelCache>>, config: &AppConfig, force_refresh: bool) -> ModelCatalog {
    let stamp = cache::stamp(config);
    match cache::plan(cache, stamp, force_refresh).await {
        Plan::Fresh(cat) | Plan::Stale(cat, false) => cat,
        Plan::Stale(cat, true) => {
            let (cache, config) = (Arc::clone(cache), config.clone());
            tokio::spawn(async move { cache::store(&cache, load(&config).await, stamp).await });
            cat
        }
        Plan::Load => {
            let fresh = load(config).await;
            cache::store(cache, fresh.clone(), stamp).await;
            fresh
        }
    }
}

/// Quét khi khởi động rồi mỗi `REFRESH_EVERY`, để bộ định tuyến luôn có danh mục mới.
pub fn spawn_refresher(cache: Arc<RwLock<ModelCache>>, config: Arc<AppConfig>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(REFRESH_EVERY);
        loop {
            tick.tick().await;
            let cat = get_models(&cache, &config, true).await;
            tracing::info!("Quét model: agy {}, claude {}, codex {}", cat.agy.len(), cat.claude.len(), cat.codex.len());
        }
    });
}

async fn load(config: &AppConfig) -> ModelCatalog {
    let claude_bin = config.claude_bin.clone();
    let claude = tokio::task::spawn_blocking(move || claude::load(&claude_bin)).await
        .unwrap_or_else(|_| claude::build(&[]));
    ModelCatalog {
        fetched_at: unix_now(),
        agy: agy::load(&config.agy_bin).await,
        claude,
        codex: codex::load(&config.codex_home),
    }
}

pub(crate) fn mk_model(id: &str, label: &str, pool: &str, heavy: bool, efforts: Vec<String>) -> ModelItem {
    ModelItem { id: id.into(), label: label.into(), pool: pool.into(), heavy, efforts }
}
