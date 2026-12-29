//! Ngưỡng tự làm mới phiên theo từng CLI, do người dùng đặt.

use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

pub const RANGE: RangeInclusive<u64> = 100_000..=1_000_000;

/// 0 = tự động theo cửa sổ của model.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RotateTokens {
    pub claude: u64,
    pub codex: u64,
    pub agy: u64,
}

impl RotateTokens {
    pub fn of(&self, cli: &str) -> u64 {
        match cli { "claude" => self.claude, "codex" => self.codex, "agy" => self.agy, _ => 0 }
    }

    /// `false` = CLI lạ, không đổi gì.
    pub fn set(&mut self, cli: &str, tokens: u64) -> bool {
        let slot = match cli { "claude" => &mut self.claude, "codex" => &mut self.codex, "agy" => &mut self.agy, _ => return false };
        *slot = tokens;
        true
    }

    pub fn is_valid(&self) -> bool {
        [self.claude, self.codex, self.agy].iter().all(|n| *n == 0 || RANGE.contains(n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_zero_or_the_range_is_accepted() {
        for (n, ok) in [(0, true), (1, false), (99_999, false), (100_000, true), (1_000_000, true), (1_000_001, false)] {
            assert_eq!(RotateTokens { codex: n, ..Default::default() }.is_valid(), ok, "{n}");
        }
        let mut t = RotateTokens::default();
        assert!(t.set("agy", 300_000) && !t.set("xyz", 1));
        assert_eq!((t.of("agy"), t.of("claude"), t.of("xyz")), (300_000, 0, 0));
    }
}
