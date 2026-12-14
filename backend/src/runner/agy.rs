//! Antigravity (`agy`) non-interactive CLI builder & stream-json parser.

use crate::config::AppConfig;
use crate::runner::question::{parse_text_question, parse_tool_question};
use crate::runner::{looks_rate_limited, CliEvent, RunSpec};
use serde_json::Value;

pub fn build_args(config: &AppConfig, spec: &RunSpec) -> Vec<String> {
    let mut args = vec!["-p".into(), spec.prompt.clone(), "--output-format".into(), "stream-json".into()];
    match spec.execution_mode.as_str() {
        "plan" => args.extend(["--mode".into(), "plan".into()]),
        "edit" => args.extend(["--mode".into(), "accept-edits".into()]),
        "turbo" => args.push("--dangerously-skip-permissions".into()),
        _ => args.extend(["--mode".into(), "auto".into()]),
    }
    let combine = !spec.model.is_empty() && !spec.effort.is_empty()
        && !["-low", "-medium", "-high", "-xhigh"].iter().any(|s| spec.model.ends_with(s))
        && !spec.model.starts_with("gemini-pro-orchestrator");
    if !spec.model.is_empty() {
        let model = if combine { format!("{}-{}", spec.model, spec.effort) } else { spec.model.clone() };
        args.extend(["--model".into(), model]);
    }
    if !combine && !spec.effort.is_empty() {
        args.extend(["--effort".into(), spec.effort.clone()]);
    }
    if spec.attach_shared_dir && config.shared_dir.exists() {
        args.extend(["--add-dir".into(), config.shared_dir.to_string_lossy().to_string()]);
    }
    if spec.attach_shared_dir {
        let dir = config.data_dir.join("workspaces").join(spec.workspace_id.as_deref().unwrap_or("sandbox"));
        if dir.is_dir() {
            args.extend(["--add-dir".into(), dir.to_string_lossy().into_owned()]);
        }
    }
    if let Some(cid) = &spec.native_session_id {
        if !cid.trim().is_empty() {
            args.extend(["-r".into(), cid.clone()]);
        }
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
    if let Some(cid) = v.get("conversation_id").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        out.push(CliEvent::SessionId(cid.to_string()));
    }
    let delta = v.pointer("/delta/text").and_then(Value::as_str).or_else(|| v.get("delta").and_then(Value::as_str));
    let response = v.get("response").and_then(Value::as_str).or_else(|| v.get("text").and_then(Value::as_str));
    if let Some(body) = delta.or(response).filter(|s| !s.is_empty()) {
        out.push(match parse_text_question(body) {
            Some(prompt) => CliEvent::Question(prompt),
            None if delta.is_some() => CliEvent::DeltaText(body.into()),
            None => CliEvent::FallbackText(body.into()),
        });
    }
    if let Some(tool) = v.get("tool_name").or_else(|| v.get("tool")).and_then(Value::as_str) {
        let tid = v.get("tool_id").and_then(Value::as_str).unwrap_or("t1").to_string();
        let phase = v.get("phase").and_then(Value::as_str).unwrap_or("completed").to_string();
        let summary = v.get("summary").and_then(Value::as_str).unwrap_or(tool).to_string();
        let input = v.get("input").or_else(|| v.get("tool_input"));
        if let Some(prompt) = input.and_then(|input| parse_tool_question(&tid, tool, input)) {
            out.push(CliEvent::Question(prompt));
        } else {
            out.push(CliEvent::Tool { tool_id: tid, name: tool.to_string(), phase, summary });
        }
    }
    if let Some(u) = v.get("usage") {
        let in_t = u.get("input_tokens").and_then(Value::as_i64).unwrap_or(0);
        let out_t = u.get("output_tokens").and_then(Value::as_i64).unwrap_or(0);
        if in_t > 0 || out_t > 0 {
            out.push(CliEvent::Usage { in_tok: in_t, out_tok: out_t, cost_micro_usd: 0 });
        }
    }
    if looks_rate_limited(trimmed) || v.get("status").and_then(Value::as_str) == Some("RESOURCE_EXHAUSTED") {
        out.push(CliEvent::RateLimited { retry_after: 60, detail: "agy 429 rate limit".into() });
    }
    out
}
