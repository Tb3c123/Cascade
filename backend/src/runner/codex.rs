//! OpenAI Codex (`codex exec`) non-interactive CLI builder & JSONL parser.

use crate::config::AppConfig;
use crate::error::AppError;
use crate::runner::question::parse_tool_question;
use crate::runner::{context_dirs, looks_rate_limited, CliEvent, RunSpec};
use serde_json::Value;

pub fn build_args(config: &AppConfig, spec: &RunSpec) -> Result<Vec<String>, AppError> {
    if !spec.ephemeral && spec.execution_mode == "edit" && !spec.bwrap_ready {
        return Err(AppError::Conflict(
            "Codex sandbox ghi file cần bwrap; hãy chọn chế độ Turbo hoặc đổi CLI khác.".into(),
        ));
    }
    let is_resume = !spec.ephemeral && spec.native_session_id.as_ref().is_some_and(|s| !s.trim().is_empty());
    let mut args = vec!["exec".into()];
    // Cờ sandbox thuộc `exec`: đặt sau `resume` thì codex từ chối.
    match spec.execution_mode.as_str() {
        "plan" | "verify" => args.extend(["--sandbox".into(), "read-only".into()]),
        "turbo" => args.push("--dangerously-bypass-approvals-and-sandbox".into()),
        // Auto ngang quyền agy/claude: sandbox của codex chặn mạng, Docker và ghi tệp (PO chọn 16/12).
        "auto" => args.extend(["--sandbox".into(), "danger-full-access".into(), "-c".into(), "approval_policy=\"never\"".into()]),
        // edit: ghi trong dự án, không hỏi duyệt. `--approve-for-me` xung đột với `--sandbox`.
        // Codex khóa `.git` và mạng theo mặc định, nên phải mở thì git commit/fetch/push mới chạy.
        // Dùng `-c` thay `--add-dir` vì `resume` không nhận `--add-dir`.
        _ => {
            let mut roots = context_dirs(config, spec);
            roots.extend(crate::worktree::git::git_dir(&spec.cwd).map(|d| d.to_string_lossy().into_owned()));
            args.extend([
                "--sandbox".into(), "workspace-write".into(),
                "-c".into(), "approval_policy=\"never\"".into(),
                "-c".into(), "sandbox_workspace_write.network_access=true".into(),
                "-c".into(), format!("sandbox_workspace_write.writable_roots={}", serde_json::json!(roots)),
            ]);
        }
    }
    if is_resume {
        args.push("resume".into());
    }
    args.extend(["--json".into(), "--skip-git-repo-check".into()]);
    // Lượt remote: `-c mcp_servers={}` chỉ gộp thêm, không xóa; phải bỏ hẳn config.toml, apps và plugin.
    if spec.is_restricted() {
        args.extend(["--ignore-user-config", "--disable", "apps", "--disable", "plugins"].map(String::from));
    }
    if spec.ephemeral {
        args.push("--ephemeral".into());
    }
    if !spec.model.is_empty() {
        args.extend(["-m".into(), spec.model.clone()]);
    }
    if !spec.effort.is_empty() {
        args.extend(["-c".into(), format!("model_reasoning_effort=\"{}\"", spec.effort)]);
    }
    if is_resume {
        if let Some(tid) = &spec.native_session_id {
            args.push(tid.clone());
        }
    }
    args.push(spec.prompt.clone());
    Ok(args)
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
    match v.get("type").and_then(Value::as_str).unwrap_or("") {
        _ if v["item"]["type"] == "reasoning" => {
            if let Some(thinking) = v.pointer("/item/text").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                out.push(CliEvent::Thinking(thinking.into()));
            }
        }
        "thread.started" => {
            if let Some(tid) = v.get("thread_id").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                out.push(CliEvent::SessionId(tid.to_string()));
            }
        }
        "item.started" | "item.completed" => {
            let phase = if v["type"] == "item.started" { "started" } else { "completed" };
            let Some(item) = v.get("item") else { return out; };
            let itype = item.get("type").and_then(Value::as_str).unwrap_or("");
            let tid = item.get("id").and_then(Value::as_str).unwrap_or("i0").to_string();
            if itype == "agent_message" && phase == "completed" {
                if let Some(txt) = item.get("text").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                    out.push(CliEvent::DeltaText(txt.into()));
                }
            } else if matches!(itype, "command_execution" | "file_change") {
                let sum = item.get("command").and_then(Value::as_str).unwrap_or(itype).chars().take(120).collect();
                out.push(CliEvent::Tool { tool_id: tid, name: itype.into(), phase: phase.into(), summary: sum });
            } else {
                let name = item.get("name").or_else(|| item.get("tool")).and_then(Value::as_str).unwrap_or(itype);
                let input = item.get("input").unwrap_or(&item["arguments"]);
                let decoded = input.as_str().and_then(|args| serde_json::from_str(args).ok());
                if let Some(prompt) = parse_tool_question(&tid, name, decoded.as_ref().unwrap_or(input)) {
                    out.push(CliEvent::Question(prompt));
                }
            }
        }
        "turn.completed" => {
            let in_t = v.pointer("/usage/input_tokens").and_then(Value::as_i64).unwrap_or(0);
            let out_t = v.pointer("/usage/output_tokens").and_then(Value::as_i64).unwrap_or(0);
            if in_t > 0 || out_t > 0 {
                out.push(CliEvent::Usage { in_tok: in_t, out_tok: out_t, cost_micro_usd: 0 });
            }
        }
        "error" | "turn.failed" => {
            if looks_rate_limited(trimmed) {
                out.push(CliEvent::RateLimited { retry_after: 60, detail: "codex 429 rate limit".into() });
            } else {
                let msg = v.pointer("/error/message").and_then(Value::as_str).unwrap_or("codex error");
                out.push(CliEvent::ErrorText(msg.to_string()));
            }
        }
        _ => {}
    }
    out
}
