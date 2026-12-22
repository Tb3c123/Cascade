//! Xếp lại thứ tự CLI theo gói và % quota còn lại.

use super::should_use_3p;
use crate::orchestrator::settings::OrchestratorSettings;
use crate::quota::CliQuotaView;
use std::collections::HashMap;

type Quotas<'a> = HashMap<&'a str, &'a CliQuotaView>;

/// Dung lượng tương đối của gói; không rõ thì coi như gói trả phí cơ bản.
fn plan_weight(plan: Option<&str>) -> f64 {
    let p = plan.unwrap_or_default().to_ascii_lowercase();
    if p.contains("free") { 1.0 } else if ["max", "ultra", "team"].iter().any(|k| p.contains(k)) { 10.0 } else { 4.0 }
}

/// % đã dùng (cửa sổ căng nhất) của nhóm quota sẽ bị trừ; chưa đo được = 0.
fn used_pct(settings: &OrchestratorSettings, cli: &str, q: Option<&CliQuotaView>) -> f64 {
    let Some(view) = q else { return 0.0 };
    let (h5, week) = if cli == "agy" && should_use_3p(settings, q) {
        (view.agy_3p_h5_used_pct, view.agy_3p_week_used_pct)
    } else {
        (view.h5_used_pct, view.week_used_pct)
    };
    h5.unwrap_or(0.0).max(week.unwrap_or(0.0))
}

fn lower(tier: &str) -> &'static str {
    if matches!(tier, "deep" | "orchestrator") { "balanced" } else { "light" }
}

/// Trả về thứ tự mới và tier dùng thật. CLI ưu tiên còn dùng được thì giữ nguyên thứ tự;
/// nếu không, CLI còn dư nhiều nhất lên trước. Mọi CLI đều chạm ngưỡng thì giữ thứ tự và hạ một tier.
pub(super) fn arrange<'t>(
    settings: &OrchestratorSettings, quotas: &Quotas<'_>, order: Vec<String>, tier: &'t str,
) -> (Vec<String>, &'t str) {
    let used = |c: &str| used_pct(settings, c, quotas.get(c).copied());
    let weight = |c: &str| plan_weight(quotas.get(c).and_then(|q| q.plan_type.as_deref()));
    let room = |c: &str| (100.0 - used(c)).max(0.0) * weight(c);
    let full = |c: &str| used(c) >= f64::from(settings.quota_rotate_pct);
    if order.iter().all(|c| full(c)) {
        return (order, lower(tier));
    }
    let heavy = matches!(tier, "deep" | "orchestrator");
    let paid_left = order.iter().any(|c| weight(c) > 1.0 && !full(c));
    let avoid = |c: &str| full(c) || (heavy && paid_left && weight(c) <= 1.0);
    let rotate = order.first().is_some_and(|c| avoid(c));
    let (mut later, mut ready): (Vec<String>, Vec<String>) = order.into_iter().partition(|c| avoid(c));
    let by_room = |a: &String, b: &String| room(b).total_cmp(&room(a));
    if rotate { ready.sort_by(by_room); }
    later.sort_by(by_room);
    ready.append(&mut later);
    (ready, tier)
}
