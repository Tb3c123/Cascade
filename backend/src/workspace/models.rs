//! Live CLI model catalog loader (agy models, claude aliases, codex models_cache.json).

use crate::auth::unix_now;
use crate::config::AppConfig;
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::RwLock;

const CACHE_TTL_SECS: i64 = 600;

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

#[derive(Default)]
pub struct ModelCache {
    catalog: Option<ModelCatalog>,
}

pub async fn get_models(
    cache: &RwLock<ModelCache>,
    config: &AppConfig,
    force_refresh: bool,
) -> ModelCatalog {
    let now = unix_now();
    if !force_refresh {
        let guard = cache.read().await;
        if let Some(cat) = &guard.catalog {
            if now - cat.fetched_at < CACHE_TTL_SECS {
                return cat.clone();
            }
        }
    }
    let fresh = ModelCatalog {
        fetched_at: now,
        agy: load_agy_models(&config.agy_bin).await,
        claude: load_claude_models(),
        codex: load_codex_models(&config.codex_home),
    };
    let mut guard = cache.write().await;
    guard.catalog = Some(fresh.clone());
    fresh
}

async fn load_agy_models(agy_bin: &str) -> Vec<ModelItem> {
    let fut = Command::new(agy_bin).arg("models").output();
    if let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(8), fut).await {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let parsed = parse_agy_models(&text);
            if !parsed.is_empty() {
                return parsed;
            }
        }
    }
    vec![
        mk_model("gemini-4-hydrogen-low", "Gemini 4 Hydrogen (Low)", "gemini", false, vec![]),
        mk_model("gemini-4-hydrogen-medium", "Gemini 4 Hydrogen (Medium)", "gemini", false, vec![]),
        mk_model("gemini-4-neon-medium", "Gemini 4 Neon (Medium)", "gemini", false, vec![]),
        mk_model("gemini-pro-orchestrator-neon", "Orchestrator (Neon)", "gemini", false, vec![]),
        mk_model("claude-sonnet-5-5-medium", "Claude Sonnet 5.5 (Medium)", "3p", false, vec![]),
        mk_model("claude-opus-5-5-medium", "Claude Opus 5.5 (Medium)", "3p", true, vec![]),
    ]
}

pub fn parse_agy_models(stdout: &str) -> Vec<ModelItem> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        let Some((id, label)) = trimmed.split_once('\t') else {
            continue;
        };
        let id = id.trim();
        let label = label.trim();
        if id.is_empty() || id.contains(' ') {
            continue;
        }
        let pool = if id.starts_with("claude-") || id.starts_with("gpt-") {
            "3p"
        } else {
            "gemini"
        };
        let heavy = id.ends_with("-high") || id.ends_with("-xhigh") || id.contains("opus");
        out.push(mk_model(id, label, pool, heavy, vec![]));
    }
    out
}

fn load_claude_models() -> Vec<ModelItem> {
    let efforts = vec!["low".into(), "medium".into(), "high".into()];
    vec![
        mk_model("haiku", "Claude Haiku (Alias)", "anthropic", false, efforts.clone()),
        mk_model("sonnet", "Claude Sonnet (Alias)", "anthropic", false, efforts.clone()),
        mk_model("opus", "Claude Opus (Alias)", "anthropic", true, efforts.clone()),
        mk_model("claude-sonnet-5-5", "Claude Sonnet 5.5", "anthropic", false, efforts.clone()),
        mk_model("claude-opus-5-5", "Claude Opus 5.5", "anthropic", true, efforts),
    ]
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
    ModelItem {
        id: id.to_string(),
        label: label.to_string(),
        pool: pool.to_string(),
        heavy,
        efforts,
    }
}
