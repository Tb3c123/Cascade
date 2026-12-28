//! 3-CLI Quota & Usage Telemetry Collector (agy usage --json + codex/claude logs).

pub mod agy_usage;
pub mod cli_probes;
pub mod collector;
pub mod local_logs;
pub(crate) mod reap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CliQuotaView {
    pub cli: String,
    pub source: String,
    pub observed_at: Option<i64>,
    pub stale: bool,
    pub cooldown_until: Option<i64>,
    pub h5_used_pct: Option<f64>,
    pub h5_reset_at: Option<String>,
    pub week_used_pct: Option<f64>,
    pub week_reset_at: Option<String>,
    pub agy_3p_h5_used_pct: Option<f64>,
    pub agy_3p_week_used_pct: Option<f64>,
    pub agy_3p_h5_reset_at: Option<String>,
    pub agy_3p_week_reset_at: Option<String>,
    pub cost_day_usd: Option<f64>,
    pub cost_week_usd: Option<f64>,
    pub tokens_5h: Option<u64>,
    pub plan_type: Option<String>,
}

impl CliQuotaView {
    pub fn unknown(cli: &str) -> Self {
        Self {
            cli: cli.to_string(),
            source: "unknown".to_string(),
            ..Self::default()
        }
    }
}
