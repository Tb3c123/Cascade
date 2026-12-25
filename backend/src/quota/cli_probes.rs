//! Live non-LLM quota probes for `claude /usage` and `codex app-server`.

use crate::quota::{reap, CliQuotaView};
use serde_json::Value;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

pub async fn probe_claude_quota(claude_bin: &str, now: i64) -> Option<CliQuotaView> {
    let mut cmd = Command::new(claude_bin);
    cmd.args(["-p", "--no-session-persistence", "--output-format", "json", "/usage"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let raw = reap::capture(cmd, Duration::from_secs(10)).await?;
    parse_claude_usage_text(&String::from_utf8_lossy(&raw), now)
}

pub fn parse_claude_usage_text(raw: &str, now: i64) -> Option<CliQuotaView> {
    let text = serde_json::from_str::<Value>(raw.trim())
        .ok()
        .filter(|v| !v.get("is_error").and_then(Value::as_bool).unwrap_or(false))
        .and_then(|v| v.get("result").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| raw.to_string());
    let mut view = CliQuotaView {
        cli: "claude".into(),
        source: "claude /usage".into(),
        observed_at: Some(now),
        ..CliQuotaView::default()
    };
    for line in text.lines() {
        let low = line.to_lowercase();
        let pct = parse_pct(line);
        let reset = parse_reset(line);
        if low.contains("current session") || low.contains("five hour") || low.contains("5-hour") {
            if pct.is_some() { view.h5_used_pct = pct; }
            if reset.is_some() { view.h5_reset_at = reset; }
        } else if low.contains("current week") || low.contains("weekly") {
            if pct.is_some() { view.week_used_pct = pct; }
            if reset.is_some() { view.week_reset_at = reset; }
        }
    }
    (view.h5_used_pct.is_some() || view.week_used_pct.is_some()).then_some(view)
}

pub async fn probe_codex_quota(codex_bin: &str, now: i64) -> Option<CliQuotaView> {
    let mut cmd = Command::new(codex_bin);
    cmd.arg("app-server")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    reap::own_group(&mut cmd);
    let mut child = cmd.spawn().ok()?;
    let mut stdin = child.stdin.take()?;
    let stdout = child.stdout.take()?;
    let rpc = concat!(
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"clientInfo\":{\"name\":\"cascade\",\"version\":\"0.1\"}}}\n",
        "{\"jsonrpc\":\"2.0\",\"method\":\"initialized\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"account/rateLimits/read\",\"params\":{}}\n"
    );
    if stdin.write_all(rpc.as_bytes()).await.is_err() || stdin.flush().await.is_err() {
        reap::kill_and_reap(&mut child).await;
        return None;
    }
    let mut lines = BufReader::new(stdout).lines();
    let res = tokio::time::timeout(Duration::from_secs(5), async {
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(view) = parse_codex_rpc_response(&line, now) {
                return Some(view);
            }
        }
        None
    })
    .await
    .ok()
    .flatten();
    // Giữ stdin mở tới khi dừng xong, để trưởng nhóm chưa tự thoát trước lệnh dừng cả nhóm.
    reap::kill_and_reap(&mut child).await;
    drop(stdin);
    res
}

pub fn parse_codex_rpc_response(line: &str, now: i64) -> Option<CliQuotaView> {
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    if v.get("id").and_then(Value::as_i64) != Some(2) {
        return None;
    }
    let rl = v.pointer("/result/rateLimits")?;
    let h5 = rl.pointer("/primary/usedPercent").and_then(Value::as_f64);
    let wk = rl.pointer("/secondary/usedPercent").and_then(Value::as_f64);
    if h5.is_none() && wk.is_none() {
        return None;
    }
    Some(CliQuotaView {
        cli: "codex".into(),
        source: "codex app-server".into(),
        observed_at: Some(now),
        h5_used_pct: h5,
        h5_reset_at: rl.pointer("/primary/resetsAt").and_then(Value::as_i64).map(|t| t.to_string()),
        week_used_pct: wk,
        week_reset_at: rl.pointer("/secondary/resetsAt").and_then(Value::as_i64).map(|t| t.to_string()),
        plan_type: rl.get("planType").and_then(Value::as_str).map(str::to_string),
        ..CliQuotaView::default()
    })
}

fn parse_pct(line: &str) -> Option<f64> {
    let idx = line.find('%')?;
    let token = line[..idx].split_whitespace().last()?;
    token.trim_start_matches('(').parse::<f64>().ok()
}

fn parse_reset(line: &str) -> Option<String> {
    let idx = line.to_lowercase().find("resets ")?;
    let val = line[idx + 7..].trim();
    (!val.is_empty()).then(|| val.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_live_claude_and_codex_outputs() {
        let cl = r#"{"type":"result","is_error":false,"result":"Current session: 18% used · resets Dec 9, 2:49pm (UTC)\nCurrent week (all models): 3% used · resets Dec 12, 7:59pm (UTC)"}"#;
        let cv = parse_claude_usage_text(cl, 1000).unwrap();
        assert_eq!(cv.h5_used_pct, Some(18.0));
        assert_eq!(cv.week_used_pct, Some(3.0));
        assert_eq!(cv.h5_reset_at.as_deref(), Some("Dec 9, 2:49pm (UTC)"));
        let cx = r#"{"id":2,"result":{"rateLimits":{"primary":{"usedPercent":3,"resetsAt":1796838182},"secondary":{"usedPercent":7,"resetsAt":1796896501},"planType":"plus"}}}"#;
        let xv = parse_codex_rpc_response(cx, 1000).unwrap();
        assert_eq!(xv.h5_used_pct, Some(3.0));
        assert_eq!(xv.week_used_pct, Some(7.0));
        assert_eq!(xv.h5_reset_at.as_deref(), Some("1796838182"));
        assert_eq!(xv.plan_type.as_deref(), Some("plus"));
    }
}
