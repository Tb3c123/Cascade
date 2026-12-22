//! Bộ đệm danh mục model: trả bản cũ ngay rồi làm mới ở nền; tệp chạy agy/claude hay cache codex đổi
//! thì tải lại liền. Giữ bản mới nhất để bộ dựng lệnh agy và bộ định tuyến (`stale`) tra cứu.

use super::{ModelCatalog, ModelItem};
use crate::auth::unix_now;
use crate::config::AppConfig;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock as StdLock};
use std::time::UNIX_EPOCH;
use tokio::sync::RwLock;

const TTL_SECS: i64 = 300;
static AGY: StdLock<Vec<ModelItem>> = StdLock::new(Vec::new());
static LATEST: StdLock<Option<ModelCatalog>> = StdLock::new(None);

#[derive(Default)]
pub struct ModelCache { pub(super) catalog: Option<ModelCatalog>, pub(super) agy_stamp: u64, refreshing: bool }

pub fn mtime(path: &Path) -> u64 {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

/// Dấu thay đổi chung: đổi sau `agy update`, khi cập nhật Claude Code, hoặc khi codex ghi lại cache model.
pub fn stamp(config: &AppConfig) -> u64 {
    let claude = super::claude::resolve_binary(&config.claude_bin).map_or(0, |p| mtime(&p));
    mtime(&which(&config.agy_bin)) ^ claude.rotate_left(21) ^ mtime(&config.codex_home.join("models_cache.json")).rotate_left(42)
}

/// Bản danh mục mới nhất đã tải (chưa tải lần nào thì `None`).
pub fn latest() -> Option<ModelCatalog> { LATEST.read().ok()?.clone() }

pub(super) fn which(bin: &str) -> PathBuf {
    if bin.contains('/') || bin.contains('\\') { return bin.into(); }
    std::env::var_os("PATH").into_iter().flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .map(|d| d.join(bin)).find(|p| p.is_file()).unwrap_or_else(|| bin.into())
}

pub enum Plan { Fresh(ModelCatalog), Stale(ModelCatalog, bool), Load }

/// `Stale(bản cũ, có cần chạy làm mới ở nền)`; chỉ một lần làm mới chạy cùng lúc.
pub async fn plan(cache: &Arc<RwLock<ModelCache>>, stamp: u64, force: bool) -> Plan {
    let mut c = cache.write().await;
    let Some(cat) = c.catalog.clone().filter(|_| !force && c.agy_stamp == stamp) else { return Plan::Load };
    if unix_now() - cat.fetched_at < TTL_SECS { return Plan::Fresh(cat); }
    let start = !c.refreshing;
    c.refreshing = true;
    Plan::Stale(cat, start)
}

pub async fn store(cache: &Arc<RwLock<ModelCache>>, cat: ModelCatalog, stamp: u64) {
    if let Ok(mut agy) = AGY.write() { agy.clone_from(&cat.agy); }
    if let Ok(mut l) = LATEST.write() { *l = Some(cat.clone()); }
    let mut c = cache.write().await;
    c.catalog = Some(cat);
    c.agy_stamp = stamp;
    c.refreshing = false;
}

/// Model agy gửi kèm mức suy nghĩ: chỉ ghép `-mức` khi danh mục có biến thể đó.
/// Danh mục chưa tải thì giữ cách cũ (ghép). Trả mức phải dùng, hoặc `None` nếu model không có biến thể.
pub fn agy_effort(model: &str, effort: &str) -> Option<String> {
    let agy = AGY.read().ok()?;
    let Some(item) = agy.iter().find(|m| m.id == model) else { return Some(effort.to_string()) };
    if item.efforts.is_empty() { return None; }
    if item.efforts.iter().any(|e| e == effort) { return Some(effort.to_string()); }
    let rank = |e: &str| ["low", "medium", "high", "xhigh", "max"].iter().position(|x| *x == e).unwrap_or(1);
    item.efforts.iter().min_by_key(|e| rank(e).abs_diff(rank(effort))).cloned()
}

#[cfg(test)]
pub fn set_agy(items: Vec<ModelItem>) { if let Ok(mut agy) = AGY.write() { *agy = items; } }

#[cfg(test)]
mod tests {
    use super::*;
    fn item(id: &str, efforts: &[&str]) -> ModelItem {
        ModelItem { id: id.into(), label: id.into(), pool: "gemini".into(), heavy: false, efforts: efforts.iter().map(|e| e.to_string()).collect() }
    }
    #[test]
    fn effort_suffix_only_when_the_variant_exists() {
        set_agy(vec![item("gemini-helium", &["low", "medium", "high", "xhigh"]), item("gemini-new", &[]), item("gemini-top", &["high", "xhigh"])]);
        assert_eq!(agy_effort("gemini-helium", "medium").as_deref(), Some("medium"));
        assert_eq!(agy_effort("gemini-new", "medium"), None, "model không có biến thể");
        assert_eq!(agy_effort("gemini-top", "low").as_deref(), Some("high"), "chọn mức gần nhất");
        assert_eq!(agy_effort("chua-co", "low").as_deref(), Some("low"), "model lạ giữ cách cũ");
    }
}
