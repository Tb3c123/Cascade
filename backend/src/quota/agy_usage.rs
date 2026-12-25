//! Probe `agy usage --json` to extract Gemini and 3P (Claude/GPT) 5h & Weekly quotas.

use crate::auth::unix_now;
use crate::quota::{reap, CliQuotaView};
use serde_json::Value;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

pub async fn probe_agy_quota(agy_bin: &str) -> Option<CliQuotaView> {
    let mut cmd = Command::new(agy_bin);
    cmd.args(["usage", "--json"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let raw = reap::capture(cmd, Duration::from_secs(8)).await?;
    let text = String::from_utf8_lossy(&raw);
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
                "3p-5h" => {
                    view.agy_3p_h5_used_pct = Some(used);
                    view.agy_3p_h5_reset_at = reset;
                }
                "3p-weekly" => {
                    view.agy_3p_week_used_pct = Some(used);
                    view.agy_3p_week_reset_at = reset;
                }
                _ => {}
            }
        }
    }
    Some(view)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_third_party_pool_with_reset_times() {
        let raw = r#"{"command":{"data":{"groups":[{"buckets":[
            {"id":"3p-weekly","remaining_fraction":0.52,"reset_time":"2026-12-17T13:41:21Z"},
            {"id":"3p-5h","remaining_fraction":1}]}]}}}"#;
        let v = parse_agy_usage_json(raw, 1000).unwrap();
        assert_eq!(v.agy_3p_week_used_pct, Some(48.0));
        assert_eq!(v.agy_3p_week_reset_at.as_deref(), Some("2026-12-17T13:41:21Z"));
        assert_eq!(v.agy_3p_h5_used_pct, Some(0.0));
        assert_eq!(v.agy_3p_h5_reset_at, None);
    }
}
