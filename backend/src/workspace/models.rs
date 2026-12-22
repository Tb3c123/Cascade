//! Live CLI model catalog loader (agy models, claude aliases, codex models_cache.json).
use crate::auth::unix_now;
use crate::config::AppConfig;
use serde::Serialize;
use serde_json::Value;
use std::{fs, path::Path, sync::Arc, time::Duration};
use tokio::{process::Command, sync::RwLock};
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
pub use super::model_cache::ModelCache;
use super::model_cache::{self as mc, Plan};

pub async fn get_models(cache: &Arc<RwLock<ModelCache>>, config: &AppConfig, force_refresh: bool) -> ModelCatalog {
    let stamp = mc::agy_stamp(&config.agy_bin);
    match mc::plan(cache, stamp, force_refresh).await {
        Plan::Fresh(cat) | Plan::Stale(cat, false) => cat,
        Plan::Stale(cat, true) => {
            let (cache, config) = (Arc::clone(cache), config.clone());
            tokio::spawn(async move { mc::store(&cache, load(&config).await, stamp).await });
            cat
        }
        Plan::Load => {
            let fresh = load(config).await;
            mc::store(cache, fresh.clone(), stamp).await;
            fresh
        }
    }
}
async fn load(config: &AppConfig) -> ModelCatalog {
    ModelCatalog {
        fetched_at: unix_now(),
        agy: load_agy_models(&config.agy_bin).await,
        claude: load_claude_models(),
        codex: load_codex_models(&config.codex_home),
    }
}
async fn load_agy_models(agy_bin: &str) -> Vec<ModelItem> {
    let fut = Command::new(agy_bin).arg("models").output();
    if let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(8), fut).await {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let parsed = parse_agy_models(&text);
            if !parsed.is_empty() { return parsed; }
        }
    }
    group_agy_models(vec![
        mk_model("gemini-4-hydrogen-low", "Gemini 4 Hydrogen (Low)", "gemini", false, vec![]),
        mk_model("gemini-4-hydrogen-medium", "Gemini 4 Hydrogen (Medium)", "gemini", false, vec![]),
        mk_model("gemini-4-neon-medium", "Gemini 4 Neon (Medium)", "gemini", false, vec![]),
        mk_model("gemini-pro-orchestrator-neon", "Orchestrator (Neon)", "gemini", false, vec![]),
        mk_model("claude-sonnet-5-5-medium", "Claude Sonnet 5.5 (Medium)", "3p", false, vec![]),
        mk_model("claude-opus-5-5-medium", "Claude Opus 5.5 (Medium)", "3p", true, vec![]),
    ])
}
pub fn parse_agy_models(stdout: &str) -> Vec<ModelItem> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        let Some((id, label)) = line.trim().split_once('\t') else { continue };
        let id = id.trim();
        if id.is_empty() || id.contains(' ') {
            continue;
        }
        let pool = if id.starts_with("claude-") || id.starts_with("gpt-") {
            "3p"
        } else {
            "gemini"
        };
        let heavy = id.ends_with("-high") || id.ends_with("-xhigh") || id.contains("opus");
        out.push(mk_model(id, label.trim(), pool, heavy, vec![]));
    }
    group_agy_models(out)
}
pub fn group_agy_models(raw: Vec<ModelItem>) -> Vec<ModelItem> {
    let order = ["low", "medium", "high", "xhigh", "max"];
    let mut grouped: Vec<ModelItem> = Vec::new();
    for mut item in raw {
        let suffix = order.iter().find(|e| item.id.ends_with(&format!("-{e}")));
        let Some(effort) = suffix else {
            item.efforts.clear();
            grouped.push(item);
            continue;
        };
        item.id.truncate(item.id.len() - effort.len() - 1);
        let label_lower = item.label.to_lowercase();
        if let Some(tail) = order.iter().map(|e| format!(" ({e})")).find(|t| label_lower.ends_with(t)) {
            item.label.truncate(item.label.len() - tail.len());
        }
        item.heavy = false;
        item.efforts = vec![effort.to_string()];
        if let Some(existing) = grouped.iter_mut().find(|m| m.id == item.id && !m.efforts.is_empty()) {
            if !existing.efforts.contains(&effort.to_string()) {
                existing.efforts.push(effort.to_string());
                existing.efforts.sort_by_key(|e| order.iter().position(|v| v == e));
            }
        } else {
            grouped.push(item);
        }
    }
    grouped
}
/// Claude Code không có lệnh liệt kê model; alias luôn trỏ bản mới nhất, id cụ thể cập nhật tay.
const CLAUDE_MODELS: [(&str, &str, bool); 9] = [
    ("fable", "Claude Fable (Alias)", true), ("opus", "Claude Opus (Alias)", true),
    ("sonnet", "Claude Sonnet (Alias)", false), ("haiku", "Claude Haiku (Alias)", false),
    ("claude-fable-5-2", "Claude Fable 5.2", true), ("claude-opus-5-6", "Claude Opus 5.6", true),
    ("claude-sonnet-5-6", "Claude Sonnet 5.6", false), ("claude-haiku-5-5", "Claude Haiku 5.5", false),
    ("claude-opus-5-5", "Claude Opus 5.5", true),
];
fn load_claude_models() -> Vec<ModelItem> {
    let efforts: Vec<String> = ["low", "medium", "high", "xhigh", "max"].map(String::from).to_vec();
    CLAUDE_MODELS.iter().map(|(id, label, heavy)| mk_model(id, label, "anthropic", *heavy, efforts.clone())).collect()
}
fn load_codex_models(codex_home: &Path) -> Vec<ModelItem> {
    let efforts = vec!["low".into(), "medium".into(), "high".into()];
    let raw = fs::read_to_string(codex_home.join("models_cache.json")).ok();
    let arr = raw
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.get("models").and_then(Value::as_array).cloned())
        .unwrap_or_default();
    let list: Vec<ModelItem> = arr
        .iter()
        .filter_map(|m| m.get("slug").and_then(Value::as_str))
        .map(|s| mk_model(s, s, "openai", s.contains("astra") || s.contains("terra"), efforts.clone()))
        .collect();
    if !list.is_empty() {
        return list;
    }
    vec![
        mk_model("gpt-6-luna", "gpt-6-luna", "openai", false, efforts.clone()),
        mk_model("gpt-6.1-sol", "gpt-6.1-sol", "openai", false, efforts.clone()),
        mk_model("gpt-6.2-astra", "gpt-6.2-astra", "openai", true, efforts),
    ]
}
fn mk_model(id: &str, label: &str, pool: &str, heavy: bool, efforts: Vec<String>) -> ModelItem {
    ModelItem { id: id.into(), label: label.into(), pool: pool.into(), heavy, efforts }
}
