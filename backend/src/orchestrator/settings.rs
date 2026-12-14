//! Customizable Orchestrator configuration (4-tier model map, agy 3p pool, role routes).
use crate::auth::unix_now;
use crate::db::settings_repo;
use crate::error::AppError;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TierTarget {
    pub model: String,
    pub effort: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RoleRoute {
    pub cli: String,
    pub tier: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContextGuardConfig {
    pub warn_turns: u32,
    pub rollover_turns: u32,
    pub warn_bytes: u64,
    pub rollover_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OrchestratorSettings {
    #[serde(default = "default_true")]
    pub auto_wrap_up: bool,
    pub rotation_order: Vec<String>,
    pub use_agy_3p_pool: bool,
    pub gemini_low_threshold_pct: u8,
    pub auto_max_effort: String,
    pub background_tier: String,
    pub tier_map: BTreeMap<String, BTreeMap<String, TierTarget>>,
    pub role_routes: BTreeMap<String, RoleRoute>,
    pub context_guard: ContextGuardConfig,
}

fn default_true() -> bool { true }
impl Default for OrchestratorSettings {
    fn default() -> Self {
        Self {
            auto_wrap_up: true,
            rotation_order: vec!["agy".into(), "claude".into(), "codex".into()],
            use_agy_3p_pool: true,
            gemini_low_threshold_pct: 20,
            auto_max_effort: "medium".into(),
            background_tier: "light".into(),
            tier_map: default_tier_map(),
            role_routes: default_role_routes(),
            context_guard: ContextGuardConfig {
                warn_turns: 10,
                rollover_turns: 15,
                warn_bytes: 3 * 1024 * 1024,
                rollover_bytes: 5 * 1024 * 1024,
            },
        }
    }
}

impl OrchestratorSettings {
    pub fn validate(&self) -> Result<(), AppError> {
        if self.rotation_order.is_empty() {
            return Err(AppError::BadRequest("rotation_order không được rỗng.".into()));
        }
        for c in &self.rotation_order {
            if !matches!(c.as_str(), "agy" | "claude" | "codex") {
                return Err(AppError::BadRequest(format!("CLI không hợp lệ: {c}")));
            }
        }
        if self.gemini_low_threshold_pct > 100 {
            return Err(AppError::BadRequest("Ngưỡng % pool phải nằm trong 0..=100.".into()));
        }
        if !matches!(self.auto_max_effort.as_str(), "low" | "medium" | "high") {
            return Err(AppError::BadRequest("auto_max_effort không hợp lệ.".into()));
        }
        if !matches!(self.background_tier.as_str(), "light" | "balanced" | "deep" | "orchestrator") {
            return Err(AppError::BadRequest("background_tier không hợp lệ.".into()));
        }
        for (tier, map) in &self.tier_map {
            if !matches!(tier.as_str(), "light" | "balanced" | "deep" | "orchestrator") {
                return Err(AppError::BadRequest(format!("Tier không hợp lệ: {tier}")));
            }
            for (cli, tgt) in map {
                if !matches!(cli.as_str(), "agy" | "claude" | "codex") || tgt.model.trim().is_empty() {
                    return Err(AppError::BadRequest(format!("Cấu hình model cho {tier}.{cli} sai.")));
                }
            }
        }
        if self.context_guard.warn_turns == 0 || self.context_guard.rollover_turns < self.context_guard.warn_turns {
            return Err(AppError::BadRequest("Ngưỡng context_guard không hợp lệ.".into()));
        }
        Ok(())
    }
}

pub fn load_settings(conn: &Connection) -> Result<OrchestratorSettings, AppError> {
    let Some(raw) = settings_repo::get_orchestrator_json(conn)? else {
        return Ok(OrchestratorSettings::default());
    };
    serde_json::from_str(&raw).map_err(|e| AppError::Internal(format!("parse orchestrator settings: {e}")))
}

pub fn save_settings(conn: &Connection, cfg: &OrchestratorSettings) -> Result<(), AppError> {
    cfg.validate()?;
    let json = serde_json::to_string(cfg)
        .map_err(|e| AppError::Internal(format!("serialize orchestrator settings: {e}")))?;
    settings_repo::save_orchestrator_json(conn, &json, unix_now())
}

fn default_tier_map() -> BTreeMap<String, BTreeMap<String, TierTarget>> {
    let entry = |a: (&str, &str), c: (&str, &str), x: (&str, &str)| {
        BTreeMap::from([
            ("agy".into(), TierTarget { model: a.0.into(), effort: a.1.into() }),
            ("claude".into(), TierTarget { model: c.0.into(), effort: c.1.into() }),
            ("codex".into(), TierTarget { model: x.0.into(), effort: x.1.into() }),
        ])
    };
    BTreeMap::from([
        ("light".into(), entry(("gemini-4-hydrogen", "low"), ("haiku", "low"), ("gpt-6-luna", "low"))),
        ("balanced".into(), entry(("gemini-4-hydrogen", "medium"), ("sonnet", "medium"), ("gpt-6.1-sol", "medium"))),
        ("deep".into(), entry(("gemini-4-neon", "medium"), ("opus", "medium"), ("gpt-6.2-astra", "medium"))),
        ("orchestrator".into(), entry(("gemini-pro-orchestrator-neon", "medium"), ("opus", "medium"), ("gpt-6.2-astra", "medium"))),
    ])
}

fn default_role_routes() -> BTreeMap<String, RoleRoute> {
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
