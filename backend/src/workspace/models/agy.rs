//! Danh mục agy: chạy `agy models`, gộp biến thể theo mức suy nghĩ.
use super::{mk_model, ModelItem};
use std::time::Duration;
use tokio::process::Command;

pub(super) async fn load(agy_bin: &str) -> Vec<ModelItem> {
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
