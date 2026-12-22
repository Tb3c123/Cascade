//! Bảng model theo tier và tuyến theo vai trò mặc định.

use super::{RoleRoute, TierTarget};
use std::collections::BTreeMap;

pub(super) fn default_tier_map() -> BTreeMap<String, BTreeMap<String, TierTarget>> {
    let entry = |a: (&str, &str), c: (&str, &str), x: (&str, &str)| {
        BTreeMap::from([
            ("agy".into(), TierTarget { model: a.0.into(), effort: a.1.into() }),
            ("claude".into(), TierTarget { model: c.0.into(), effort: c.1.into() }),
            ("codex".into(), TierTarget { model: x.0.into(), effort: x.1.into() }),
        ])
    };
    BTreeMap::from([
        ("light".into(), entry(("gemini-4-hydrogen", "low"), ("haiku", "low"), ("gpt-6-luna", "low"))),
        ("balanced".into(), entry(("gemini-4-hydrogen", "medium"), ("sonnet", "medium"), ("gpt-6-luna", "medium"))),
        ("deep".into(), entry(("gemini-4-neon", "high"), ("opus", "high"), ("gpt-6-luna", "high"))),
        ("orchestrator".into(), entry(("gemini-pro-orchestrator-neon", "medium"), ("opus", "medium"), ("gpt-6-luna", "medium"))),
    ])
}

pub(super) fn default_role_routes() -> BTreeMap<String, RoleRoute> {
    let r = |cli: &str, tier: &str| RoleRoute { cli: cli.into(), tier: tier.into() };
    BTreeMap::from([
        ("director".into(), r("agy", "orchestrator")),
        ("dev-pm-lead".into(), r("agy", "orchestrator")),
        ("dev-architect".into(), r("claude", "deep")),
        ("dev-backend".into(), r("claude", "balanced")),
        ("dev-frontend".into(), r("claude", "balanced")),
        ("dev-ux-ui".into(), r("claude", "balanced")),
        ("dev-qa-tester".into(), r("codex", "balanced")),
        ("dev-refactor".into(), r("codex", "light")),
        ("dev-security-reviewer".into(), r("claude", "deep")),
        ("dept-nas-ops".into(), r("agy", "light")),
        ("dept-media".into(), r("agy", "light")),
        ("tech-secretary".into(), r("codex", "balanced")),
    ])
}
