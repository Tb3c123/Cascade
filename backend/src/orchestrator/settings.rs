//! Customizable Orchestrator configuration (4-tier model map, agy 3p pool, role routes).
use crate::auth::unix_now;
use crate::db::settings_repo;
use crate::error::AppError;
use crate::session::context_size::ContextGuardConfig;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod defaults;
mod task_routes;
use defaults::{default_role_routes, default_tier_map};
pub use task_routes::TaskRoute;
use task_routes::{default_quota_rotate_pct, default_task_routes};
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
pub struct OrchestratorSettings {
    /// Không còn tác dụng từ 0.44.1, giữ lại để lùi về 0.43 không mất cài đặt.
    #[serde(default)]
    pub auto_wrap_up: bool,
    pub rotation_order: Vec<String>,
    pub use_agy_3p_pool: bool,
    pub gemini_low_threshold_pct: u8,
    pub auto_max_effort: String,
    pub background_tier: String,
    pub tier_map: BTreeMap<String, BTreeMap<String, TierTarget>>,
    pub role_routes: BTreeMap<String, RoleRoute>,
    pub context_guard: ContextGuardConfig,
    /// Dùng quá % quota này thì router xoay sang CLI còn dư.
    #[serde(default = "default_quota_rotate_pct")]
    pub quota_rotate_pct: u8,
    #[serde(default = "default_task_routes")]
    pub task_routes: BTreeMap<String, TaskRoute>,
}

impl Default for OrchestratorSettings {
    fn default() -> Self {
        Self {
            auto_wrap_up: false,
            rotation_order: vec!["agy".into(), "claude".into(), "codex".into()],
            use_agy_3p_pool: true,
            gemini_low_threshold_pct: 20,
            auto_max_effort: "medium".into(),
            background_tier: "light".into(),
            tier_map: default_tier_map(),
            role_routes: default_role_routes(),
            context_guard: ContextGuardConfig::default(),
            quota_rotate_pct: default_quota_rotate_pct(),
            task_routes: default_task_routes(),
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
        if !self.context_guard.is_valid() {
            return Err(AppError::BadRequest("Ngưỡng context_guard không hợp lệ.".into()));
        }
        task_routes::validate(self.quota_rotate_pct, &self.task_routes)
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
