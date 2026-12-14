//! Claude Code (`claude`) non-interactive CLI builder & stream-json parser.

use crate::config::AppConfig;
use crate::runner::question::{parse_text_question, parse_tool_question};
use crate::runner::{looks_rate_limited, CliEvent, RunSpec};
use serde_json::Value;

pub fn build_args(config: &AppConfig, spec: &RunSpec) -> Vec<String> {
    let mut args = vec![
        "-p".into(),
        spec.prompt.clone(),
        "--output-format".into(),
        "stream-json".into(),
        "--verbose".into(),
        "--include-partial-messages".into(),
    ];
    match spec.execution_mode.as_str() {
        "plan" => args.extend([
            "--permission-mode".into(), "plan".into(),
            "--disallowedTools".into(), "Edit,Write,Bash".into(),
        ]),
        "edit" => args.extend([
            "--permission-mode".into(), "acceptEdits".into(),
            "--permission-prompts".into(), "none".into(),
        ]),
        "turbo" => args.extend([
            "--permission-mode".into(), "bypassPermissions".into(),
            "--dangerously-skip-permissions".into(),
        ]),
        _ => args.extend(["--permission-mode".into(), "auto".into()]),
    }
    if !spec.model.is_empty() {
        args.extend(["--model".into(), spec.model.clone()]);
    }
    if !spec.effort.is_empty() {
        args.extend(["--effort".into(), spec.effort.clone()]);
    }
    if spec.attach_shared_dir && config.shared_dir.exists() {
        args.extend(["--add-dir".into(), config.shared_dir.to_string_lossy().to_string()]);
    }
    if spec.ephemeral {
        args.push("--no-session-persistence".into());
    } else if let Some(sid) = &spec.native_session_id {
        if !sid.trim().is_empty() {
            args.extend(["-r".into(), sid.clone()]);
        }
    } else {
        let short_title: String = spec.thread_title.chars().take(48).collect();
        let prefix = spec.workspace_id.as_deref().filter(|s| !s.is_empty()).unwrap_or("OmniChat");
        args.extend(["-n".into(), format!("[{prefix}] {short_title}")]);
    }
    args
}

pub fn parse_line(line: &str) -> Vec<CliEvent> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return vec![];
    }
    let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
        return if looks_rate_limited(trimmed) {
            vec![CliEvent::RateLimited { retry_after: 60, detail: trimmed.into() }]
        } else {
            vec![]
        };
    };
    let mut out = Vec::new();
    let kind = v.get("type").and_then(Value::as_str).unwrap_or("");
    if let Some(sid) = v.get("session_id").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        out.push(CliEvent::SessionId(sid.to_string()));
    }
    match kind {
        "stream_event" => {
            if let Some(txt) = v.pointer("/event/delta/text").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                out.push(match parse_text_question(txt) {
                    Some(prompt) => CliEvent::Question(prompt),
                    None => CliEvent::DeltaText(txt.into()),
                });
            }
            if let Some(thinking) = v.pointer("/event/delta/thinking").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                out.push(CliEvent::Thinking(thinking.into()));
            }
        }
        "assistant" => {
            if let Some(arr) = v.pointer("/message/content").and_then(Value::as_array) {
                for item in arr {
                    match item.get("type").and_then(Value::as_str) {
                        Some("tool_use") => {
                            let name = item.get("name").and_then(Value::as_str).unwrap_or("tool").to_string();
                            let tid = item.get("id").and_then(Value::as_str).unwrap_or("t1").to_string();
                            if let Some(prompt) = parse_tool_question(&tid, &name, &item["input"]) {
                                out.push(CliEvent::Question(prompt));
                                continue;
                            }
                            let sum = item.get("input").map(|x| x.to_string().chars().take(120).collect()).unwrap_or_default();
                            out.push(CliEvent::Tool { tool_id: tid, name, phase: "started".into(), summary: sum });
                        }
                        Some("thinking") => {
                            if let Some(thinking) = item.get("thinking").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                                out.push(CliEvent::Thinking(thinking.into()));
                            }
                        }
                        Some("text") => {
                            if let Some(t) = item.get("text").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                                out.push(match parse_text_question(t) {
                                    Some(prompt) => CliEvent::Question(prompt),
                                    None => CliEvent::FallbackText(t.into()),
                                });
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        "result" => {
            if let Some(t) = v.get("result").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                out.push(match parse_text_question(t) {
                    Some(prompt) => CliEvent::Question(prompt),
                    None => CliEvent::FallbackText(t.into()),
                });
            }
            let is_err = v.get("is_error").and_then(Value::as_bool) == Some(true);
            if v.get("api_error_status").and_then(Value::as_u64) == Some(429) || (is_err && looks_rate_limited(trimmed)) {
                out.push(CliEvent::RateLimited { retry_after: 60, detail: "claude 429 rate limit".into() });
            } else if is_err {
                out.push(CliEvent::ErrorText(v.get("result").and_then(Value::as_str).unwrap_or("claude error").into()));
            }
            if let Some(mu) = v.get("modelUsage").and_then(Value::as_object) {
                let (mut i_t, mut o_t, mut micro) = (0i64, 0i64, 0i64);
                for entry in mu.values() {
                    i_t += entry.get("inputTokens").and_then(Value::as_i64).unwrap_or(0);
                    o_t += entry.get("outputTokens").and_then(Value::as_i64).unwrap_or(0);
                    let usd = entry.get("costUSD").and_then(Value::as_f64).unwrap_or(0.0);
                    micro += (usd * 1_000_000.0).round() as i64;
                }
                if i_t > 0 || o_t > 0 || micro > 0 {
                    out.push(CliEvent::Usage { in_tok: i_t, out_tok: o_t, cost_micro_usd: micro });
                }
            }
        }
        _ => {}
    }
    out
}
