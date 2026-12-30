//! Antigravity (`agy`) non-interactive CLI builder & stream-json parser.

use crate::config::AppConfig;
use crate::runner::question::parse_tool_question;
use crate::runner::{agy_project, context_dirs, looks_rate_limited, skill_dirs, CliEvent, RunSpec};
use serde_json::Value;

pub fn build_args(config: &AppConfig, spec: &RunSpec) -> Vec<String> {
    let mut args = vec!["-p".into(), spec.prompt.clone(), "--output-format".into(), "stream-json".into()];
    match spec.execution_mode.as_str() {
        "plan" | "verify" => args.extend(["--mode".into(), "plan".into()]),
        "edit" => args.extend(["--mode".into(), "accept-edits".into()]),
        "turbo" => args.push("--dangerously-skip-permissions".into()),
        _ => args.extend(["--mode".into(), "auto".into()]),
    }
    let combine = !spec.model.is_empty() && !spec.effort.is_empty()
        && !["-low", "-medium", "-high", "-xhigh", "-max"].iter().any(|s| spec.model.ends_with(s))
        && !spec.model.starts_with("gemini-pro-orchestrator");
    // Model không có biến thể thì gửi nguyên tên, không ghép đuôi mức (id ghép sẽ không tồn tại).
    let fitted = if combine { crate::workspace::models::cache::agy_effort(&spec.model, &spec.effort) } else { None };
    let combine = fitted.is_some();
    if !spec.model.is_empty() {
        let model = match &fitted { Some(e) => format!("{}-{e}", spec.model), None => spec.model.clone() };
        args.extend(["--model".into(), model]);
    }
    if !combine && !spec.effort.is_empty() {
        args.extend(["--effort".into(), spec.effort.clone()]);
    }
    for dir in context_dirs(config, spec).into_iter().chain(skill_dirs(config, spec)) {
        args.extend(["--add-dir".into(), dir]);
    }
    match spec.native_session_id.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
        Some(cid) => args.extend(["-r".into(), cid.to_string()]),
        None if !spec.ephemeral => {
            if let Some(id) = agy_project::resolve_or_create(config, &spec.cwd, spec.workspace_id.as_deref()) {
                args.extend(["--project".into(), id]);
            }
        }
        None => {}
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
    let read_text = |paths: &[&str]| {
        paths.iter().find_map(|path| v.pointer(path).and_then(Value::as_str).filter(|s| !s.is_empty()))
    };
    let mut out = Vec::new();
    if let Some(cid) = read_text(&["/conversation_id", "/step_update/conversation_id", "/result/conversation_id"]) {
        out.push(CliEvent::SessionId(cid.to_string()));
    }
    if let Some(thinking) = read_text(&["/step_update/thinking_delta", "/step_update/thought", "/delta/thinking"]) {
        out.push(CliEvent::Thinking(thinking.into()));
    }
    let delta = read_text(&["/step_update/text_delta", "/delta/text", "/delta"]);
    let response = read_text(&["/result/response", "/response", "/text"]);
    if let Some(body) = delta.or(response) {
        out.push(if delta.is_some() { CliEvent::DeltaText(body.into()) } else { CliEvent::FallbackText(body.into()) });
    }
    if let Some(tool) = read_text(&["/step_update/tool_name", "/tool_name", "/tool"]) {
        let tid = read_text(&["/step_update/tool_id", "/tool_id"]).unwrap_or("t1").to_string();
        let phase = read_text(&["/step_update/state", "/state", "/phase"]).unwrap_or("completed").to_string();
        let parameters = v.pointer("/step_update/tool_info/parameters").filter(|p| !p.is_null());
        let summary = parameters.map(|p| p.as_str().map_or_else(|| p.to_string(), str::to_owned))
            .unwrap_or_else(|| read_text(&["/summary"]).unwrap_or(tool).to_string());
        let input = parameters.or_else(|| v.get("input")).or_else(|| v.get("tool_input"));
        let decoded = input.and_then(Value::as_str).and_then(|raw| serde_json::from_str(raw).ok());
        if let Some(prompt) = decoded.as_ref().or(input).and_then(|input| parse_tool_question(&tid, tool, input)) {
            out.push(CliEvent::Question(prompt));
        } else {
            out.push(CliEvent::Tool { tool_id: tid, name: tool.to_string(), phase, summary });
        }
    }
    if let Some(u) = ["/result/usage", "/step_update/usage", "/usage"].iter()
        .find_map(|path| v.pointer(path).filter(|u| u.is_object()))
    {
        let in_t = u.get("input_tokens").and_then(Value::as_i64).unwrap_or(0);
        let out_t = u.get("output_tokens").and_then(Value::as_i64).unwrap_or(0);
        if in_t > 0 || out_t > 0 {
            out.push(CliEvent::Usage { in_tok: in_t, out_tok: out_t, cost_micro_usd: 0 });
        }
    }
    let is_err = v.get("type").and_then(Value::as_str) == Some("error")
        || v.get("is_error").and_then(Value::as_bool) == Some(true)
        || v.get("error").filter(|e| !e.is_null()).is_some();
    if v.get("status").and_then(Value::as_str) == Some("RESOURCE_EXHAUSTED")
        || (is_err && looks_rate_limited(trimmed))
    {
        out.push(CliEvent::RateLimited { retry_after: 60, detail: "agy 429 rate limit".into() });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_agy_1_5_30_stream_json() {
        let init = parse_line(r#"{"type":"init","conversation_id":"c1"}"#);
        assert!(matches!(init.as_slice(), [CliEvent::SessionId(id)] if id == "c1"));

        let step = parse_line(r#"{"type":"step_update","step_update":{
            "conversation_id":"c1","text_delta":"Hello","thinking_delta":"Plan",
            "tool_name":"read_file","state":"started","tool_info":{"parameters":{"path":"a"}}
        }}"#);
        assert!(matches!(step.as_slice(), [
            CliEvent::SessionId(id), CliEvent::Thinking(thinking), CliEvent::DeltaText(text),
            CliEvent::Tool { name, phase, summary, .. }
        ] if id == "c1" && thinking == "Plan" && text == "Hello" && name == "read_file"
            && phase == "started" && summary == r#"{"path":"a"}"#));

        let question = parse_line(r#"{"type":"step_update","step_update":{"tool_name":"ask_question",
            "tool_info":{"parameters":{"questions":[{"question":"Continue?"}]}}}}"#);
        assert!(matches!(question.as_slice(), [CliEvent::Question(q)] if q.questions[0].question == "Continue?"));

        let result = parse_line(r#"{"type":"result","result":{"conversation_id":"c1",
            "response":"test_429_failover","usage":{"input_tokens":4290,"output_tokens":5}}}"#);
        assert!(matches!(result.as_slice(), [CliEvent::SessionId(id), CliEvent::FallbackText(text),
            CliEvent::Usage { in_tok: 4290, out_tok: 5, cost_micro_usd: 0 }] if id == "c1" && text == "test_429_failover"));
    }
}
