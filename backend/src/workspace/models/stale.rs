//! Phát hiện model đã bị CLI bỏ (không còn trong danh mục) và đề xuất bản mới nhất cùng dòng.
//! Bộ định tuyến chỉ tạm thay khi chạy; cài đặt của người dùng giữ nguyên tới khi họ bấm Áp dụng.
use super::{ModelCatalog, ModelItem};

const EFFORTS: [&str; 5] = ["-low", "-medium", "-high", "-xhigh", "-max"];

fn items<'a>(cat: &'a ModelCatalog, cli: &str) -> &'a [ModelItem] {
    match cli { "agy" => &cat.agy, "claude" => &cat.claude, "codex" => &cat.codex, _ => &[] }
}

fn base(model: &str) -> &str {
    EFFORTS.iter().find_map(|s| model.strip_suffix(s)).unwrap_or(model)
}

/// Còn trong danh mục (so cả dạng có đuôi mức như `claude-opus-5-5-medium` của agy).
fn known(list: &[ModelItem], model: &str) -> bool {
    list.iter().any(|m| m.id == model || m.id == base(model))
}

/// Tên dòng model: bỏ các phần là số. `gpt-6.2-astra` → `gpt-astra`, `claude-opus-5-5` → `claude-opus`.
fn family(id: &str) -> String {
    id.split(['-', '.']).filter(|p| !p.chars().all(|c| c.is_ascii_digit())).collect::<Vec<_>>().join("-")
}

fn version(id: &str) -> Vec<u32> {
    id.split(['-', '.']).filter_map(|p| p.parse().ok()).collect()
}

/// Bản mới nhất cùng dòng; không có thì model đầu cùng hãng (`gpt`, `claude`…), cuối cùng là model đầu danh mục.
fn suggest(list: &[ModelItem], model: &str) -> Option<String> {
    let fam = family(base(model));
    let vendor = |id: &str| id.split('-').next().unwrap_or("").to_string();
    list.iter().filter(|m| family(&m.id) == fam).max_by_key(|m| version(&m.id))
        .or_else(|| list.iter().find(|m| vendor(&m.id) == vendor(model)))
        .or_else(|| list.first()).map(|m| m.id.clone())
}

/// Model dùng thật khi định tuyến: còn thì giữ, mất thì thay; danh mục chưa tải hay rỗng thì giữ nguyên.
pub fn resolve(cli: &str, model: &str) -> String {
    let Some(cat) = super::cache::latest() else { return model.to_string() };
    resolve_in(&cat, cli, model)
}

/// Bản mới nhất cùng dòng (giữ đuôi mức của agy), dù bản cũ còn; dùng cho nhóm 3P của agy.
pub fn newest(cli: &str, model: &str) -> String {
    let Some(cat) = super::cache::latest() else { return model.to_string() };
    let list = items(&cat, cli);
    let fam = family(base(model));
    let Some(m) = list.iter().filter(|m| family(&m.id) == fam).max_by_key(|m| version(&m.id)) else { return model.to_string() };
    format!("{}{}", m.id, &model[base(model).len()..])
}

pub fn resolve_in(cat: &ModelCatalog, cli: &str, model: &str) -> String {
    let list = items(cat, cli);
    if model.trim().is_empty() || list.is_empty() || known(list, model) {
        return model.to_string();
    }
    let Some(new) = suggest(list, model) else { return model.to_string() };
    let suffix = &model[base(model).len()..];
    let new = if cli == "agy" && !suffix.is_empty() { format!("{new}{suffix}") } else { new };
    tracing::info!("Model {cli}/{model} không còn trong danh mục, tạm dùng {new}");
    new
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::models::mk_model;
    fn cat() -> ModelCatalog {
        let m = |id: &str| mk_model(id, id, "x", false, vec![]);
        ModelCatalog {
            fetched_at: 0,
            agy: vec![m("gemini-4-neon"), m("claude-opus-5-6"), m("claude-opus-5-5")],
            claude: vec![m("opus"), m("claude-opus-5-6")],
            codex: vec![m("gpt-6-luna"), m("gpt-5.6-luna")],
        }
    }
    #[test]
    fn replaces_only_missing_models() {
        let c = cat();
        assert_eq!(resolve_in(&c, "codex", "gpt-6-luna"), "gpt-6-luna");
        assert_eq!(resolve_in(&c, "codex", "gpt-6.2-astra"), "gpt-6-luna", "không có dòng astra → model đầu");
        assert_eq!(resolve_in(&c, "codex", "gpt-5-luna"), "gpt-6-luna", "cùng dòng luna, bản mới nhất");
        assert_eq!(resolve_in(&c, "agy", "claude-opus-4-8-medium"), "claude-opus-5-6-medium");
        assert_eq!(resolve_in(&c, "agy", "claude-opus-5-5-medium"), "claude-opus-5-5-medium");
        assert_eq!(resolve_in(&c, "claude", "opus"), "opus");
        assert_eq!(resolve_in(&ModelCatalog::default(), "codex", "gpt-x"), "gpt-x");
    }
}
