//! Danh mục codex: đọc `models_cache.json` do codex tự làm mới, bỏ model `visibility: "hide"`.
use super::{mk_model, ModelItem};
use serde_json::Value;
use std::path::Path;

/// Các mức giao diện Cascade hiển thị được (`EffortLevel` ở frontend).
const KNOWN: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

pub(super) fn load(codex_home: &Path) -> Vec<ModelItem> {
    let raw = std::fs::read_to_string(codex_home.join("models_cache.json")).unwrap_or_default();
    let list = parse(&raw);
    if !list.is_empty() {
        return list;
    }
    let efforts: Vec<String> = ["low", "medium", "high"].map(String::from).to_vec();
    vec![mk_model("gpt-6-luna", "gpt-6-luna", "openai", false, efforts)]
}

pub fn parse(raw: &str) -> Vec<ModelItem> {
    let Ok(v) = serde_json::from_str::<Value>(raw) else { return vec![] };
    let arr = v.get("models").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut rows: Vec<(i64, ModelItem)> = arr.iter().filter_map(|m| {
        let slug = m.get("slug").and_then(Value::as_str)?;
        if m.get("visibility").and_then(Value::as_str) == Some("hide") { return None; }
        let label = m.get("display_name").and_then(Value::as_str).unwrap_or(slug);
        let mut efforts: Vec<String> = m.get("supported_reasoning_levels").and_then(Value::as_array)
            .map(|l| l.iter().filter_map(|e| e.get("effort").and_then(Value::as_str))
                .filter(|e| KNOWN.contains(e)).map(String::from).collect())
            .unwrap_or_default();
        if efforts.is_empty() { efforts = ["low", "medium", "high"].map(String::from).to_vec(); }
        let heavy = slug.contains("astra") || slug.contains("terra");
        let prio = m.get("priority").and_then(Value::as_i64).unwrap_or(i64::MAX);
        Some((prio, mk_model(slug, label, "openai", heavy, efforts)))
    }).collect();
    rows.sort_by_key(|(p, _)| *p);
    rows.into_iter().map(|(_, m)| m).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn hides_internal_models_and_reads_efforts() {
        let raw = r#"{"models":[
            {"slug":"gpt-reserve","visibility":"hide","priority":1},
            {"slug":"gpt-5.6-luna","display_name":"GPT-5.6-Luna","visibility":"list","priority":4},
            {"slug":"gpt-6-luna","display_name":"GPT-6-Luna","visibility":"list","priority":2,
             "supported_reasoning_levels":[{"effort":"low"},{"effort":"max"}]}]}"#;
        let items = super::parse(raw);
        assert_eq!(items.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["gpt-6-luna", "gpt-5.6-luna"]);
        assert_eq!(items[0].label, "GPT-6-Luna");
        assert_eq!(items[0].efforts, ["low", "max"]);
    }
}
