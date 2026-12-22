use super::*;

fn quota(cli: &str, plan: &str, used: f64) -> CliQuotaView {
    CliQuotaView { plan_type: Some(plan.into()), h5_used_pct: Some(used), ..CliQuotaView::unknown(cli) }
}

fn route(quotas: &[CliQuotaView], cli: &str, group: &str) -> Vec<RouteCandidate> {
    plan_route(&OrchestratorSettings::default(), quotas, &RouteRequest {
        cli, model: None, effort: None, tier: "", agent_role: "free",
        auto_failover: true, now: 0, task_group: Some(group),
    })
}

fn clis(out: &[RouteCandidate]) -> Vec<&str> { out.iter().map(|c| c.cli.as_str()).collect() }

#[test]
fn task_group_sets_the_order_while_quota_is_fine() {
    let q = [quota("agy", "ultra", 0.0), quota("claude", "pro", 50.0), quota("codex", "plus", 84.0)];
    assert_eq!(clis(&route(&q, "auto", "qa")), ["codex", "claude", "agy"]);
    assert_eq!(clis(&route(&q, "auto", "backend")), ["claude", "codex", "agy"]);
}

#[test]
fn rotates_away_from_clis_over_the_threshold() {
    let q = [quota("agy", "pro", 10.0), quota("claude", "max", 85.0), quota("codex", "plus", 20.0)];
    let out = route(&q, "auto", "backend");
    assert_eq!(clis(&out), ["agy", "codex", "claude"], "agy còn dư nhiều hơn codex");
    let q = [quota("agy", "pro", 10.0), quota("claude", "max", 20.0), quota("codex", "plus", 90.0)];
    assert_eq!(clis(&route(&q, "auto", "qa"))[0], "claude");
}

#[test]
fn weekly_window_counts_too() {
    let mut claude = quota("claude", "max", 10.0);
    claude.week_used_pct = Some(95.0);
    assert_ne!(clis(&route(&[claude], "auto", "backend"))[0], "claude");
}

#[test]
fn keeps_deep_work_off_a_free_plan() {
    let mut s = OrchestratorSettings::default();
    s.task_routes.get_mut("review").unwrap().cli_order = vec!["codex".into(), "claude".into()];
    let q = [quota("claude", "max", 55.0), quota("codex", "free", 20.0)];
    let req = RouteRequest {
        cli: "auto", model: None, effort: None, tier: "", agent_role: "free",
        auto_failover: true, now: 0, task_group: Some("review"),
    };
    let out = plan_route(&s, &q, &req);
    assert_eq!(clis(&out).last(), Some(&"codex"));
    assert_eq!(clis(&route(&q, "auto", "qa"))[0], "codex", "việc vừa vẫn giao được cho gói free");
    let mut agy = quota("agy", "pro", 99.0);
    agy.agy_3p_h5_used_pct = Some(99.0);
    let dry = [agy, quota("claude", "max", 99.0), quota("codex", "free", 20.0)];
    assert_eq!(clis(&route(&dry, "auto", "review"))[0], "codex", "không còn gói trả phí nào dư");
}

#[test]
fn lowers_the_tier_when_every_cli_is_exhausted() {
    let q = [quota("agy", "pro", 90.0), quota("claude", "max", 90.0), quota("codex", "plus", 90.0)];
    let mut s = OrchestratorSettings::default();
    s.use_agy_3p_pool = false;
    s.gemini_low_threshold_pct = 0;
    let out = plan_route(&s, &q, &RouteRequest {
        cli: "auto", model: None, effort: None, tier: "deep", agent_role: "free",
        auto_failover: true, now: 0, task_group: Some("review"),
    });
    assert_eq!(clis(&out), ["claude", "codex", "agy"], "giữ thứ tự ưu tiên");
    let balanced = &s.tier_map["balanced"]["claude"];
    assert_eq!((out[0].model.clone(), &out[0].effort), (resolve("claude", &balanced.model), &balanced.effort));
}

#[test]
fn manual_choice_is_not_rotated() {
    let q = [quota("claude", "max", 99.0), quota("codex", "plus", 0.0)];
    assert_eq!(clis(&route(&q, "claude", "backend"))[0], "claude");
}
