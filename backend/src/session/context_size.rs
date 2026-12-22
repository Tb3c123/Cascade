//! Kích thước ngữ cảnh thật của phiên claude, và mức cảnh báo tương ứng.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContextGuardConfig {
    pub warn_turns: u32,
    pub rollover_turns: u32,
    pub warn_bytes: u64,
    pub rollover_bytes: u64,
    // Cài đặt lưu trước 0.15.0 chưa có hai ngưỡng này.
    #[serde(default = "default_warn_tokens")]
    pub warn_tokens: u64,
    #[serde(default = "default_rollover_tokens")]
    pub rollover_tokens: u64,
}

fn default_warn_tokens() -> u64 { 150_000 }
fn default_rollover_tokens() -> u64 { 200_000 }

impl Default for ContextGuardConfig {
    fn default() -> Self {
        Self {
            warn_turns: 10, rollover_turns: 15, warn_bytes: 3 * 1024 * 1024, rollover_bytes: 5 * 1024 * 1024,
            warn_tokens: default_warn_tokens(), rollover_tokens: default_rollover_tokens(),
        }
    }
}

impl ContextGuardConfig {
    pub fn is_valid(&self) -> bool {
        self.warn_turns > 0 && self.rollover_turns >= self.warn_turns && self.warn_tokens > 0 && self.rollover_tokens >= self.warn_tokens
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

/// Chạm bất kỳ ngưỡng nào (lượt, dung lượng, token) là tính. CLI không đo được token thì chỉ xét hai ngưỡng đầu.
pub fn verdict(turns: i64, bytes: i64, tokens: Option<i64>, cfg: &ContextGuardConfig) -> &'static str {
    let over = |t: u32, b: u64, k: u64| turns >= i64::from(t) || bytes >= b as i64 || tokens.is_some_and(|n| n >= k as i64);
    if over(cfg.rollover_turns, cfg.rollover_bytes, cfg.rollover_tokens) { return "rollover_due"; }
    if over(cfg.warn_turns, cfg.warn_bytes, cfg.warn_tokens) { "warn" } else { "none" }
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
    fn settings_saved_before_token_limits_still_load() {
        let old = json!({"warn_turns": 20, "rollover_turns": 30, "warn_bytes": 1, "rollover_bytes": 2});
        let cfg: ContextGuardConfig = serde_json::from_value(old).unwrap();
        assert_eq!((cfg.warn_tokens, cfg.rollover_tokens, cfg.is_valid()), (150_000, 200_000, true));
    }

    #[test]
    fn tokens_raise_the_guard_even_with_few_turns() {
        let cfg = ContextGuardConfig::default();
        assert_eq!(verdict(2, 0, Some(332_000), &cfg), "rollover_due");
        assert_eq!(verdict(2, 0, Some(150_000), &cfg), "warn");
        assert_eq!(verdict(2, 0, Some(149_999), &cfg), "none");
        assert_eq!(verdict(2, 0, None, &cfg), "none");
        assert_eq!(verdict(15, 0, None, &cfg), "rollover_due");
    }
}
