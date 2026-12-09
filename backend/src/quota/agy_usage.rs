//! Probe `agy usage --json` to extract Gemini and 3P (Claude/GPT) 5h & Weekly quotas.

use crate::auth::unix_now;
use crate::quota::CliQuotaView;
use serde_json::Value;
use std::time::Duration;
use tokio::process::Command;

pub async fn probe_agy_quota(agy_bin: &str) -> Option<CliQuotaView> {
    let fut = Command::new(agy_bin).args(["usage", "--json"]).output();
    let out = tokio::time::timeout(Duration::from_secs(8), fut).await.ok()?.ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_agy_usage_json(&text, unix_now())
}

pub fn parse_agy_usage_json(raw: &str, now: i64) -> Option<CliQuotaView> {
    let doc: Value = serde_json::from_str(raw).ok()?;
    let groups = doc.pointer("/command/data/groups")?.as_array()?;
    let mut view = CliQuotaView {
        cli: "agy".into(),
        source: "agy usage --json".into(),
        observed_at: Some(now),
        stale: false,
        ..CliQuotaView::default()
    };
    for grp in groups {
        let Some(buckets) = grp.get("buckets").and_then(Value::as_array) else {
            continue;
        };
        for b in buckets {
            let id = b.get("id").and_then(Value::as_str).unwrap_or("");
            let Some(rem) = b.get("remaining_fraction").and_then(Value::as_f64) else {
                continue;
            };
            let used = ((1.0 - rem).clamp(0.0, 1.0) * 1000.0).round() / 10.0;
            let reset = b.get("reset_time").and_then(Value::as_str).map(str::to_string);
            match id {
                "gemini-5h" => {
                    view.h5_used_pct = Some(used);
                    view.h5_reset_at = reset;
                }
                "gemini-weekly" => {
                    view.week_used_pct = Some(used);
                    view.week_reset_at = reset;
                }
                "3p-5h" => view.agy_3p_h5_used_pct = Some(used),
                "3p-weekly" => view.agy_3p_week_used_pct = Some(used),
                _ => {}
            }
        }
    }
    Some(view)
}
