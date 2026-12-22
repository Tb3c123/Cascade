//! Giới hạn của một phiên CLI: số lượt quyết định cảnh báo và Wrap-up; số token chỉ để nhắc.
//! Mỗi CLI trong chat là một phiên riêng, tính riêng và không cộng dồn.

use crate::{config::AppConfig, db::cli_session_repo::CliSessionRow, runner::RunSpec};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Cài đặt cũ còn các ngưỡng MB và token kiểu 0.15; serde bỏ qua chúng.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContextGuardConfig {
    pub warn_turns: u32,
    pub rollover_turns: u32,
    #[serde(default)]
    pub remind_tokens: RemindTokens,
}

/// Mức nhắc theo từng CLI; 0 = không nhắc.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RemindTokens {
    pub claude: u64,
    pub codex: u64,
    pub agy: u64,
}

impl Default for RemindTokens {
    fn default() -> Self { Self { claude: 400_000, codex: 300_000, agy: 400_000 } }
}

impl Default for ContextGuardConfig {
    fn default() -> Self {
        Self { warn_turns: 10, rollover_turns: 15, remind_tokens: RemindTokens::default() }
    }
}

impl ContextGuardConfig {
    pub fn is_valid(&self) -> bool { self.warn_turns > 0 && self.rollover_turns >= self.warn_turns }

    fn over_tokens(&self, cli: &str, tokens: Option<i64>) -> bool {
        let limit = match cli { "claude" => self.remind_tokens.claude, "codex" => self.remind_tokens.codex, "agy" => self.remind_tokens.agy, _ => 0 };
        limit > 0 && tokens.is_some_and(|n| u64::try_from(n).is_ok_and(|n| n >= limit))
    }
}

/// Số token model đọc ở một lần gọi; `None` nếu dòng không phải câu trả lời chính (sub-agent, lỗi tự sinh).
pub fn of_claude(line: &Value) -> Option<i64> {
    let side = line["isSidechain"] == true || line.get("parent_tool_use_id").is_some_and(|p| !p.is_null());
    if line["type"] != "assistant" || side { return None; }
    let usage = line.pointer("/message/usage")?;
    let total: i64 = ["input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"].iter()
        .filter_map(|k| usage.get(k).and_then(Value::as_i64)).sum();
    (total > 0).then_some(total)
}

/// codex không in kích thước ngữ cảnh ra stdout, chỉ ghi vào tệp phiên.
pub fn of_codex(line: &Value) -> Option<i64> {
    line.pointer("/payload/info/last_token_usage/input_tokens").and_then(Value::as_i64).filter(|n| *n > 0)
}

pub async fn measure_codex(config: &AppConfig, spec: &RunSpec, native_id: Option<&str>) -> Option<i64> {
    if spec.cli != "codex" || spec.ephemeral { return None; }
    let (dir, id) = (config.codex_home.join("sessions"), native_id?.to_string());
    tokio::task::spawn_blocking(move || crate::storage::scan::codex_context(&dir, &id)).await.ok().flatten()
}

/// agy ghi số token của từng lần gọi vào bản ghi hội thoại; đọc lỗi thì coi như không đo được.
pub async fn measure_agy(config: &AppConfig, spec: &RunSpec, native_id: Option<&str>) -> Option<i64> {
    if spec.cli != "agy" || spec.ephemeral { return None; }
    let path = crate::storage::preview::transcript_path(config, native_id?);
    tokio::task::spawn_blocking(move || crate::storage::agy::context_of(&path)).await.ok().flatten()
}

/// Đo sau lượt cho CLI không in kích thước ngữ cảnh ra stdout.
pub async fn measure(config: &AppConfig, spec: &RunSpec, native_id: Option<&str>) -> Option<i64> {
    measure_codex(config, spec, native_id).await.or(measure_agy(config, spec, native_id).await)
}

pub fn verdict(turns: i64, cfg: &ContextGuardConfig) -> &'static str {
    if turns >= i64::from(cfg.rollover_turns) { return "rollover_due"; }
    if turns >= i64::from(cfg.warn_turns) { "warn" } else { "none" }
}

/// Phiên kèm mức hiện tại theo cài đặt đang lưu, để tải lại trang vẫn thấy cảnh báo.
pub fn with_levels(sessions: Vec<CliSessionRow>, cfg: &ContextGuardConfig) -> Vec<Value> {
    sessions.into_iter().map(|s| {
        let mut row = json!(s);
        row["guard"] = json!(verdict(s.turn_count, cfg));
        let reason = super::compact::unsupported(&s.cli);
        row["compact_supported"] = json!(reason.is_none());
        row["compact_reason"] = json!(reason);
        row["over_tokens"] = json!(cfg.over_tokens(&s.cli, s.ctx_tokens));
        row
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn counts_cache_and_skips_sub_agents() {
        let usage = json!({"input_tokens": 2, "cache_read_input_tokens": 9502, "cache_creation_input_tokens": 12965, "output_tokens": 50});
        let line = |parent: Value| json!({"type": "assistant", "parent_tool_use_id": parent, "message": {"usage": usage}});
        assert_eq!(of_claude(&line(Value::Null)), Some(22469));
        assert_eq!(of_claude(&line(json!("toolu_1"))), None);
        assert_eq!(of_claude(&json!({"type": "assistant", "isSidechain": true, "message": {"usage": usage}})), None);
        assert_eq!(of_claude(&json!({"type": "assistant", "message": {"usage": {"input_tokens": 0}}})), None);
        assert_eq!(of_claude(&json!({"type": "result", "usage": usage})), None);
    }

    #[test]
    fn settings_saved_by_older_versions_still_load() {
        let old = json!({"warn_turns": 20, "rollover_turns": 30, "warn_bytes": 1, "rollover_bytes": 2, "warn_tokens": 150_000, "rollover_tokens": 200_000});
        let cfg: ContextGuardConfig = serde_json::from_value(old).unwrap();
        assert_eq!((cfg.warn_turns, cfg.rollover_turns, cfg.is_valid()), (20, 30, true));
        assert_eq!(cfg.remind_tokens, RemindTokens::default());
    }

    #[test]
    fn only_turns_decide_the_verdict() {
        let cfg = ContextGuardConfig { warn_turns: 20, rollover_turns: 30, ..Default::default() };
        assert_eq!([19, 20, 29, 30].map(|n| verdict(n, &cfg)), ["none", "warn", "warn", "rollover_due"]);
    }

    #[test]
    fn each_cli_has_its_own_token_reminder() {
        let mut cfg = ContextGuardConfig::default();
        assert!(!cfg.over_tokens("claude", Some(332_000)) && cfg.over_tokens("codex", Some(332_000)));
        assert!(!cfg.over_tokens("agy", Some(399_999)) && cfg.over_tokens("agy", Some(400_000)) && !cfg.over_tokens("claude", None));
        cfg.remind_tokens = RemindTokens { claude: 0, codex: 500_000, agy: 0 };
        assert!(!cfg.over_tokens("claude", Some(9_000_000)) && !cfg.over_tokens("codex", Some(332_000)));
    }
}
