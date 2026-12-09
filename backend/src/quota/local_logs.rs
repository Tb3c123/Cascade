//! Incremental local JSONL telemetry readers for Codex rate_limits and Claude cost-state.

use crate::quota::CliQuotaView;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn read_codex_quota(codex_home: &Path, now: i64) -> Option<CliQuotaView> {
    let mut files = collect_recent_jsonl(&codex_home.join("sessions"), 5, 12);
    files.sort_by(|a, b| b.0.cmp(&a.0));
    for (mtime, path) in files {
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Some(view) = parse_codex_jsonl(&raw, mtime.max(now - 30).min(now)) {
                return Some(view);
            }
        }
    }
    None
}

pub fn parse_codex_jsonl(raw: &str, observed_at: i64) -> Option<CliQuotaView> {
    let mut latest: Option<CliQuotaView> = None;
    for line in raw.lines().rev() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        if v.pointer("/payload/type").and_then(Value::as_str) != Some("token_count") {
            continue;
        }
        let Some(rl) = v.pointer("/payload/rate_limits") else { continue };
        let h5 = rl.pointer("/primary/used_percent").and_then(Value::as_f64);
        let h5_reset = rl.pointer("/primary/resets_at").and_then(Value::as_i64).map(|t| t.to_string());
        let wk = rl.pointer("/secondary/used_percent").and_then(Value::as_f64);
        let wk_reset = rl.pointer("/secondary/resets_at").and_then(Value::as_i64).map(|t| t.to_string());
        let plan = rl.get("plan_type").and_then(Value::as_str).map(str::to_string);
        let in_t = v.pointer("/payload/info/total_token_usage/input_tokens").and_then(Value::as_u64).unwrap_or(0);
        let out_t = v.pointer("/payload/info/total_token_usage/output_tokens").and_then(Value::as_u64).unwrap_or(0);
        latest = Some(CliQuotaView {
            cli: "codex".into(),
            source: "codex session rate_limits".into(),
            observed_at: Some(observed_at),
            h5_used_pct: h5,
            h5_reset_at: h5_reset,
            week_used_pct: wk,
            week_reset_at: wk_reset,
            tokens_5h: Some(in_t + out_t),
            plan_type: plan,
            ..CliQuotaView::default()
        });
        break;
    }
    latest
}

pub fn read_claude_usage(claude_home: &Path, now: i64) -> Option<CliQuotaView> {
    let cutoff = now - 7 * 86_400;
    let mut files = collect_recent_jsonl(&claude_home.join("projects"), 3, 40);
    files.retain(|(mtime, _)| *mtime >= cutoff);
    if files.is_empty() {
        return None;
    }
    let mut per_session: HashMap<String, (i64, f64, u64)> = HashMap::new();
    for (mtime, path) in files {
        let Ok(raw) = fs::read_to_string(&path) else { continue };
        extract_claude_cost_states(&raw, mtime, &mut per_session);
    }
    if per_session.is_empty() {
        return None;
    }
    let day_cut = now - 86_400;
    let h5_cut = now - 5 * 3600;
    let (mut cost_day, mut cost_week, mut tok_5h) = (0.0, 0.0, 0u64);
    for (ts, cost, toks) in per_session.values() {
        cost_week += cost;
        if *ts >= day_cut { cost_day += cost; }
        if *ts >= h5_cut { tok_5h += toks; }
    }
    Some(CliQuotaView {
        cli: "claude".into(),
        source: "claude local cost-state".into(),
        observed_at: Some(now),
        cost_day_usd: Some((cost_day * 10_000.0).round() / 10_000.0),
        cost_week_usd: Some((cost_week * 10_000.0).round() / 10_000.0),
        tokens_5h: Some(tok_5h),
        ..CliQuotaView::default()
    })
}

fn extract_claude_cost_states(
    raw: &str,
    fallback_ts: i64,
    out: &mut HashMap<String, (i64, f64, u64)>,
) {
    for line in raw.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        if v.get("type").and_then(Value::as_str) != Some("cost-state") {
            continue;
        }
        let sid = v.get("sessionId").and_then(Value::as_str).unwrap_or("").to_string();
        if sid.is_empty() {
            continue;
        }
        let cost = v.get("totalCostUSD").and_then(Value::as_f64).unwrap_or(0.0);
        let ts = v.get("startTime").and_then(Value::as_i64).map(|ms| ms / 1000).unwrap_or(fallback_ts);
        let mut toks = 0u64;
        if let Some(mu) = v.get("modelUsage").and_then(Value::as_object) {
            for entry in mu.values() {
                toks += entry.get("inputTokens").and_then(Value::as_u64).unwrap_or(0);
                toks += entry.get("outputTokens").and_then(Value::as_u64).unwrap_or(0);
            }
        }
        out.insert(sid, (ts, cost, toks));
    }
}

fn collect_recent_jsonl(root: &Path, max_depth: usize, max_files: usize) -> Vec<(i64, PathBuf)> {
    let mut acc = Vec::new();
    walk(root, 0, max_depth, &mut acc);
    acc.sort_by(|a, b| b.0.cmp(&a.0));
    acc.truncate(max_files);
    acc
}

fn walk(dir: &Path, depth: usize, max_depth: usize, acc: &mut Vec<(i64, PathBuf)>) {
    if depth > max_depth { return; }
    let Ok(rd) = fs::read_dir(dir) else { return; };
    for ent in rd.flatten() {
        let p = ent.path();
        if p.is_dir() {
            walk(&p, depth + 1, max_depth, acc);
        } else if p.extension().and_then(|e| e.to_str()) == Some("jsonl") {
            let mtime = ent.metadata()
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH)
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            acc.push((mtime, p));
        }
    }
}
