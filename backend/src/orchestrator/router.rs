//! Role-aware & Quota-aware CLI/Model/Effort router (supports agy 3p pool & 429 backups).

use crate::orchestrator::settings::OrchestratorSettings;
use crate::quota::CliQuotaView;
use crate::workspace::models::stale::{newest, resolve};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize)]
pub struct RouteCandidate {
    pub cli: String,
    pub model: String,
    pub effort: String,
    pub pool: String,
}

pub fn cap_effort(effort: &str, max_effort: &str) -> String {
    let rank = |e: &str| match e { "low" => 1, "medium" => 2, "high" | "xhigh" | "max" => 3, _ => 2 };
    if rank(effort) > rank(max_effort) { max_effort.to_string() } else { effort.to_string() }
}

pub struct RouteRequest<'a> {
    pub cli: &'a str,
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
    pub tier: &'a str,
    pub agent_role: &'a str,
    pub auto_failover: bool,
    pub now: i64,
}

pub fn plan_route(
    settings: &OrchestratorSettings,
    quotas: &[CliQuotaView],
    req: &RouteRequest<'_>,
) -> Vec<RouteCandidate> {
    let (req_cli, req_model, req_effort, req_tier, agent_role, auto_failover, now) =
        (req.cli, req.model, req.effort, req.tier, req.agent_role, req.auto_failover, req.now);
    let qmap: HashMap<&str, &CliQuotaView> = quotas.iter().map(|q| (q.cli.as_str(), q)).collect();
    let role_route = settings.role_routes.get(agent_role);
    let eff_tier = if req_tier.is_empty() {
        role_route.map(|r| r.tier.as_str()).unwrap_or("balanced")
    } else {
        req_tier
    };

    let mut order: Vec<String> = Vec::new();
    if req_cli != "auto" {
        order.push(req_cli.to_string());
        if auto_failover {
            for c in &settings.rotation_order { if c != req_cli { order.push(c.clone()); } }
        }
    } else {
        if let Some(rr) = role_route { order.push(rr.cli.clone()); }
        for c in &settings.rotation_order { if !order.contains(c) { order.push(c.clone()); } }
    }

    let mut out = Vec::new();
    for (idx, cli) in order.into_iter().enumerate() {
        let on_cooldown = qmap.get(cli.as_str()).and_then(|q| q.cooldown_until).is_some_and(|u| u > now);
        if on_cooldown && (req_cli == "auto" || auto_failover) {
            continue;
        }
        if req_cli != "auto" && idx == 0 {
            let def = tier_target(settings, eff_tier, &cli);
            let model = req_model.filter(|m| !m.trim().is_empty()).map(str::to_string).unwrap_or(def.0);
            let model = resolve(&cli, &model);
            let effort = req_effort.filter(|e| !e.trim().is_empty()).map(str::to_string).unwrap_or(def.1);
            out.push(RouteCandidate { cli, model, effort, pool: "manual".into() });
            continue;
        }
        if cli == "agy" {
            let q = qmap.get("agy").copied();
            if should_use_3p(settings, q) {
                let fam = if matches!(eff_tier, "deep" | "orchestrator") { "claude-opus-5-5" } else { "claude-sonnet-5-5" };
                out.push(RouteCandidate {
                    cli: "agy".into(),
                    model: newest("agy", &format!("{fam}-medium")),
                    effort: cap_effort("medium", &settings.auto_max_effort),
                    pool: "3p".into(),
                });
                continue;
            }
            if is_gemini_low(settings, q) && !settings.use_agy_3p_pool {
                continue;
            }
        }
        let (model, effort) = tier_target(settings, eff_tier, &cli);
        let model = resolve(&cli, &model);
        let capped = cap_effort(&effort, &settings.auto_max_effort);
        let pool = if cli == "agy" { "gemini" } else { "native" };
        out.push(RouteCandidate { cli, model, effort: capped, pool: pool.into() });
    }
    if out.is_empty() && req_cli == "auto" {
        for cli in &settings.rotation_order {
            let (model, effort) = tier_target(settings, eff_tier, cli);
            out.push(RouteCandidate {
                cli: cli.clone(),
                model: resolve(cli, &model),
                effort: cap_effort(&effort, &settings.auto_max_effort),
                pool: "cooldown-fallback".into(),
            });
        }
    }
    out
}

fn tier_target(settings: &OrchestratorSettings, tier: &str, cli: &str) -> (String, String) {
    if let Some(m) = settings.tier_map.get(tier).and_then(|t| t.get(cli)) {
        return (m.model.clone(), m.effort.clone());
    }
    match cli {
        "agy" => ("gemini-4-hydrogen-medium".into(), "medium".into()),
        "claude" => ("sonnet".into(), "medium".into()),
        _ => ("gpt-6-luna".into(), "medium".into()),
    }
}

fn is_gemini_low(settings: &OrchestratorSettings, agy: Option<&CliQuotaView>) -> bool {
    let Some(q) = agy else { return false };
    let used = q.h5_used_pct.unwrap_or(0.0).max(q.week_used_pct.unwrap_or(0.0));
    (100.0 - used) < f64::from(settings.gemini_low_threshold_pct)
}

fn should_use_3p(settings: &OrchestratorSettings, agy: Option<&CliQuotaView>) -> bool {
    if !settings.use_agy_3p_pool || !is_gemini_low(settings, agy) {
        return false;
    }
    let used_3p = agy
        .map(|q| q.agy_3p_h5_used_pct.unwrap_or(0.0).max(q.agy_3p_week_used_pct.unwrap_or(0.0)))
        .unwrap_or(0.0);
    used_3p < 95.0
}
