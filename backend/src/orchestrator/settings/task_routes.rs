//! Nhóm công việc: tier mặc định, thứ tự xoay CLI và ngưỡng quota để xoay.

use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TaskRoute {
    pub tier: String,
    pub cli_order: Vec<String>,
}

pub(super) fn default_quota_rotate_pct() -> u8 { 85 }

pub(super) fn default_task_routes() -> BTreeMap<String, TaskRoute> {
    [
        ("architecture", "deep", ["claude", "agy", "codex"]),
        ("backend", "balanced", ["claude", "codex", "agy"]),
        ("frontend", "balanced", ["claude", "agy", "codex"]),
        ("qa", "balanced", ["codex", "claude", "agy"]),
        ("review", "deep", ["claude", "codex", "agy"]),
        ("docs", "light", ["codex", "agy", "claude"]),
    ]
    .into_iter()
    .map(|(group, tier, order)| (group.into(), TaskRoute { tier: tier.into(), cli_order: order.map(String::from).to_vec() }))
    .collect()
}

pub(super) fn validate(rotate_pct: u8, routes: &BTreeMap<String, TaskRoute>) -> Result<(), AppError> {
    if !(10..=100).contains(&rotate_pct) {
        return Err(AppError::BadRequest("quota_rotate_pct phải nằm trong 10..=100.".into()));
    }
    for (group, route) in routes {
        let tier_ok = matches!(route.tier.as_str(), "light" | "balanced" | "deep" | "orchestrator");
        let order_ok = !route.cli_order.is_empty() && route.cli_order.iter().all(|c| matches!(c.as_str(), "agy" | "claude" | "codex"));
        if !tier_ok || !order_ok {
            return Err(AppError::BadRequest(format!("Cấu hình nhóm việc {group} sai.")));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::OrchestratorSettings;

    #[test]
    fn old_json_gets_the_new_defaults() {
        let mut old = serde_json::to_value(OrchestratorSettings::default()).unwrap();
        let map = old.as_object_mut().unwrap();
        map.remove("quota_rotate_pct");
        map.remove("task_routes");
        let cfg: OrchestratorSettings = serde_json::from_value(old).unwrap();
        assert_eq!(cfg, OrchestratorSettings::default());
        assert_eq!((cfg.quota_rotate_pct, cfg.task_routes.len()), (85, 6));
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn rejects_bad_threshold_tier_or_order() {
        let broken = |edit: fn(&mut OrchestratorSettings)| {
            let mut cfg = OrchestratorSettings::default();
            edit(&mut cfg);
            cfg.validate().is_err()
        };
        assert!(broken(|c| c.quota_rotate_pct = 9));
        assert!(broken(|c| c.quota_rotate_pct = 101));
        assert!(broken(|c| c.task_routes.get_mut("qa").unwrap().tier = "max".into()));
        assert!(broken(|c| c.task_routes.get_mut("qa").unwrap().cli_order.clear()));
        assert!(broken(|c| c.task_routes.get_mut("qa").unwrap().cli_order.push("gpt".into())));
    }
}
