//! Cài đặt bảo vệ ngữ cảnh: giới hạn lượt và ngưỡng nhắc token theo cửa sổ của model.

use super::rotate_tokens::RotateTokens;
use serde::{Deserialize, Serialize};

pub(super) const LARGE_WINDOW: u64 = 1_000_000;

/// Cài đặt cũ còn các ngưỡng MB và token kiểu 0.15; serde bỏ qua chúng.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContextGuardConfig {
    pub warn_turns: u32,
    pub rollover_turns: u32,
    /// Chỉ dùng khi `manual_remind`.
    #[serde(default)]
    pub remind_tokens: RemindTokens,
    /// Nhắc khi ngữ cảnh đạt % này của cửa sổ model.
    #[serde(default = "default_remind_pct")]
    pub remind_pct: u8,
    #[serde(default)]
    pub manual_remind: bool,
    /// Ngưỡng tự làm mới phiên do người dùng đặt.
    #[serde(default)]
    pub rotate_tokens: RotateTokens,
}

/// Mức nhắc ghi đè theo từng CLI; 0 = không nhắc.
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

fn default_remind_pct() -> u8 { 70 }

impl Default for ContextGuardConfig {
    fn default() -> Self {
        Self {
            warn_turns: 10, rollover_turns: 15, remind_tokens: RemindTokens::default(),
            remind_pct: default_remind_pct(), manual_remind: false, rotate_tokens: RotateTokens::default(),
        }
    }
}

/// Cửa sổ ngữ cảnh (token) của model; model lạ tính theo mức nhỏ để nhắc sớm.
pub fn model_context_window(cli: &str, model: &str) -> u64 {
    match cli {
        "agy" | "gemini" => LARGE_WINDOW,
        "claude" if model.to_ascii_lowercase().contains("1m") => LARGE_WINDOW,
        _ => 200_000,
    }
}

impl ContextGuardConfig {
    pub fn is_valid(&self) -> bool {
        self.warn_turns > 0 && self.rollover_turns >= self.warn_turns && (10..=100).contains(&self.remind_pct)
            && self.rotate_tokens.is_valid()
    }

    /// Ngưỡng nhắc đang áp dụng; 0 = không nhắc.
    pub fn effective_remind_tokens(&self, cli: &str, model: &str) -> u64 {
        if !self.manual_remind {
            return model_context_window(cli, model) * u64::from(self.remind_pct) / 100;
        }
        match cli { "claude" => self.remind_tokens.claude, "codex" => self.remind_tokens.codex, "agy" => self.remind_tokens.agy, _ => 0 }
    }

    /// Ngưỡng nhắc của một phiên, xét cả số token đang đọc; 0 = không nhắc.
    pub fn effective_limit(&self, cli: &str, model: &str, tokens: Option<i64>) -> u64 {
        // claude không phải lúc nào cũng ghi "1m" trong tên: đọc quá cửa sổ thường thì là bản lớn.
        let large = !self.manual_remind && cli == "claude"
            && tokens.and_then(|n| u64::try_from(n).ok()).is_some_and(|n| n > model_context_window(cli, model));
        if large { return LARGE_WINDOW * u64::from(self.remind_pct) / 100; }
        self.effective_remind_tokens(cli, model)
    }

    pub(super) fn over_tokens(&self, cli: &str, model: &str, tokens: Option<i64>) -> bool {
        let Some(n) = tokens.and_then(|n| u64::try_from(n).ok()) else { return false };
        let limit = self.effective_limit(cli, model, tokens);
        limit > 0 && n >= limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn settings_saved_by_older_versions_still_load() {
        let old = json!({"warn_turns": 20, "rollover_turns": 30, "warn_bytes": 1, "rollover_bytes": 2, "warn_tokens": 150_000, "rollover_tokens": 200_000});
        let cfg: ContextGuardConfig = serde_json::from_value(old).unwrap();
        assert_eq!((cfg.warn_turns, cfg.rollover_turns, cfg.is_valid()), (20, 30, true));
        assert_eq!((cfg.remind_pct, cfg.manual_remind, cfg.remind_tokens), (70, false, RemindTokens::default()));
        assert_eq!(cfg.rotate_tokens, RotateTokens::default());
    }

    #[test]
    fn window_depends_on_cli_and_model() {
        assert_eq!(model_context_window("agy", "gemini-4-neon"), 1_000_000);
        assert_eq!(model_context_window("gemini", ""), 1_000_000);
        assert_eq!(model_context_window("claude", "opus"), 200_000);
        assert_eq!(model_context_window("claude", "claude-fable-5[1M]"), 1_000_000);
        assert_eq!(model_context_window("codex", "gpt-6-luna"), 200_000);
    }

    #[test]
    fn reminder_follows_percent_of_the_window() {
        let mut cfg = ContextGuardConfig::default();
        assert_eq!(cfg.effective_remind_tokens("claude", "opus"), 140_000);
        assert_eq!(cfg.effective_remind_tokens("claude", "sonnet[1m]"), 700_000);
        assert!(cfg.over_tokens("codex", "", Some(140_000)) && !cfg.over_tokens("codex", "", Some(139_999)));
        assert!(!cfg.over_tokens("claude", "opus", Some(332_000)), "vượt 200K nghĩa là cửa sổ 1M");
        assert!(!cfg.over_tokens("claude", "opus", None));
        cfg.remind_pct = 50;
        assert_eq!(cfg.effective_remind_tokens("agy", ""), 500_000);
        for (pct, ok) in [(9, false), (10, true), (100, true), (101, false)] {
            cfg.remind_pct = pct;
            assert_eq!(cfg.is_valid(), ok, "{pct}");
        }
    }

    #[test]
    fn manual_numbers_override_the_percent() {
        let remind_tokens = RemindTokens { claude: 0, codex: 500_000, agy: 400_000 };
        let cfg = ContextGuardConfig { manual_remind: true, remind_tokens, ..Default::default() };
        assert!(!cfg.over_tokens("claude", "", Some(9_000_000)) && !cfg.over_tokens("codex", "", Some(332_000)));
        assert!(!cfg.over_tokens("agy", "", Some(399_999)) && cfg.over_tokens("agy", "", Some(400_000)));
    }
}
