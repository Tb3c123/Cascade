//! Cross-CLI Structured Handshake & Delta-Sync prompt builder (token-budget safe).
use crate::db::cli_session_repo::CliSessionRow;
use crate::db::thread_repo::{MessageRow, ThreadRow};
use crate::orchestrator::handoff_prompt;
use crate::workspace::slash;
use serde::Serialize;
use std::path::Path;
use std::process::Command;

#[derive(Clone, Debug, Serialize)]
pub struct HandoffInfo {
    pub from_cli: Option<String>,
    pub to_cli: String,
    pub context_messages: usize,
    pub kind: String,
}

pub fn build_turn_prompt(
    thread: &ThreadRow,
    config: &crate::config::AppConfig,
    target_cli: &str,
    sessions: &[CliSessionRow],
    recent_msgs: &[MessageRow],
    user_prompt: &str,
) -> (String, Option<HandoffInfo>) {
    let target_sess = sessions.iter().find(|s| s.cli == target_cli);
    let last_other = recent_msgs.iter().rev().find_map(|m| m.cli.clone());
    let mut blocks: Vec<String> = Vec::new();
    let mut handoff: Option<HandoffInfo> = None;
    let dir = config.data_dir.join("workspaces").join(thread.workspace_id.as_deref().unwrap_or("sandbox"));
    if target_sess.is_none() || dir.join("context.md").is_file() || dir.join("checkpoint.md").is_file() {
        let mut header = compact_role_header(thread);
        let has_agents = thread.workspace_path.as_deref().is_some_and(|p| Path::new(p).join("AGENTS.md").is_file());
        let rules = config.shared_dir.join("templates/DEV_TEAM_RULES.md");
        if !has_agents && thread.workspace_id.is_some() && rules.is_file() {
            header.push_str(&format!("\nWorkspace này chưa có AGENTS.md; quy tắc chung: {}", rules.display()));
        }
        for name in ["context.md", "checkpoint.md"] {
            let path = dir.join(name);
            if path.is_file() { header.push_str(&format!("\nWorkspace context: {}", path.display())); }
        }
        let fresh = target_sess.is_none() && !user_prompt.contains(handoff_prompt::MARKER);
        if let Some(summary) = thread.checkpoint_summary.as_ref().filter(|_| fresh) {
            header.push_str(&format!("\nPrevious thread checkpoint:\n{summary}"));
        }
        blocks.push(header);
    }
    if let Some(sess) = target_sess {
        let last_seq = sess.last_message_seq.unwrap_or(0);
        let delta: Vec<&MessageRow> = recent_msgs
            .iter()
            .filter(|m| m.seq > last_seq && !m.content.trim().is_empty())
            .collect();
        if !delta.is_empty() {
            let mut txt = String::from("[Delta Handshake — lượt mới từ CLI khác]\n");
            for m in &delta {
                txt.push_str(&format_msg(m, 350));
            }
            if let Some(gs) = git_short_status(thread.workspace_path.as_deref()) {
                txt.push_str(&gs);
            }
            blocks.push(txt);
            handoff = Some(HandoffInfo {
                from_cli: last_other,
                to_cli: target_cli.to_string(),
                context_messages: delta.len(),
                kind: "delta".into(),
            });
        }
    } else {
        let non_empty: Vec<&MessageRow> = recent_msgs
            .iter()
            .filter(|m| !m.content.trim().is_empty())
            .collect();
        let take_n = non_empty.len().min(4);
        if take_n > 0 {
            let slice = &non_empty[non_empty.len() - take_n..];
            let mut txt = format!("[Cross-CLI Handoff → {target_cli}]\n");
            for m in slice {
                txt.push_str(&format_msg(m, 350));
            }
            if let Some(gs) = git_short_status(thread.workspace_path.as_deref()) {
                txt.push_str(&gs);
            }
            blocks.push(txt);
            handoff = Some(HandoffInfo {
                from_cli: last_other,
                to_cli: target_cli.to_string(),
                context_messages: take_n,
                kind: "envelope".into(),
            });
        }
    }
    let slash_items = slash::discover_slash_items(config, thread.workspace_id.as_deref(), Some(target_cli));
    if let Some(hint) = slash::extract_slash_skill_hints(user_prompt, &slash_items) {
        blocks.push(hint);
    }
    if blocks.is_empty() {
        return (user_prompt.to_string(), None);
    }
    blocks.push(format!("[Yêu cầu hiện tại]\n{user_prompt}"));
    (blocks.join("\n\n"), handoff)
}

// Câu cũ chỉ kể "điều tra, đề xuất" nên việc code xong bị coi là trả lời thường: nói rõ khi nào bắt buộc có báo cáo.
pub const HTML_HINT: &str = "\nXong việc có sửa mã, phát hành, điều tra hoặc sự cố thì viết báo cáo .ai/REPORT-<việc>.html (kế hoạch: .ai/PLAN-<việc>.html) theo kỹ năng html-report TRƯỚC khi trả lời, rồi chỉ tóm tắt và nhắc đường dẫn trong chat. Chỉ hỏi đáp ngắn mới trả lời thẳng bằng chữ.";
fn compact_role_header(thread: &ThreadRow) -> String {
    let ws = thread.workspace_id.as_deref().unwrap_or("sandbox");
    let skills = if thread.skills.is_empty() {
        "none".to_string()
    } else {
        thread.skills.iter().map(|s| format!("dev_skills/{s}/SKILL.md")).collect::<Vec<_>>().join(", ")
    };
    let delegate_hint = format!(
        "\nĐang chạy trong Cascade UI (thread {}). Khi cần chia việc/review cho claude hoặc codex, gọi MCP tool delegate_to_cli để stream SubAgentCard & ThinkingBox lên UI. Khi cần hỏi người dùng (như /grill-me), KHÔNG dùng ask_question/AskUserQuestion nội bộ (trả rỗng ở headless); hãy gọi MCP tool cascade_ask_question (hoặc xuất [CASCADE_QUESTION]{{\"id\":\"q1\",\"questions\":[...]}}[/CASCADE_QUESTION]) rồi kết thúc lượt chờ trả lời.",
        thread.id
    );
    format!(
        "[Cascade Context]\nWorkspace: {ws} | Role: {} | Mode: {}\n\
         Tuân thủ AGENTS.md trong workspace. Skills (lazy-load nếu cần): {skills}{delegate_hint}{}",
        thread.agent_role, thread.execution_mode, if thread.workspace_id.is_some() { HTML_HINT } else { "" }
    )
}

fn format_msg(m: &MessageRow, max_chars: usize) -> String {
    let who = m.cli.as_deref().unwrap_or(&m.role);
    let snippet: String = m.content.trim().chars().take(max_chars).collect();
    format!("- [{who}]: {snippet}\n")
}

pub(crate) fn git_short_status(cwd: Option<&str>) -> Option<String> {
    let p = cwd.map(Path::new)?;
    if !p.join(".git").exists() {
        return None;
    }
    let out = Command::new("git")
        .args(["status", "--short"])
        .current_dir(p)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let lines: Vec<&str> = std::str::from_utf8(&out.stdout).ok()?.lines().take(12).collect();
    if lines.is_empty() {
        None
    } else {
        Some(format!("Git status:\n{}\n", lines.join("\n")))
    }
}
