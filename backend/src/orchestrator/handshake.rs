//! Cross-CLI Structured Handshake & Delta-Sync prompt builder (token-budget safe).
use crate::db::cli_session_repo::CliSessionRow;
use crate::db::thread_repo::{MessageRow, ThreadRow};
use crate::orchestrator::handoff_prompt;
use crate::session::{gate, header, title, visible::visible};
pub use crate::session::header::HTML_HINT;
use crate::workspace::slash;
use serde::Serialize;
use std::path::Path;
use std::process::Command;

/// Số tin gần nhất được xét khi tóm tắt cho CLI chưa thấy chúng.
pub const RECENT: usize = 40;

#[derive(Clone, Debug, Serialize)]
pub struct HandoffInfo {
    pub from_cli: Option<String>,
    pub to_cli: String,
    pub context_messages: usize,
    pub kind: String,
}

/// `recent_msgs` là các tin TRƯỚC lượt này; `user_prompt` luôn được gửi nguyên văn ở cuối.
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
    let header = header::build(thread, config, target_cli);
    if target_sess.is_none_or(|s| gate::due(s, target_cli, &header)) {
        blocks.push(header);
    }
    let fresh = target_sess.is_none() && !user_prompt.contains(handoff_prompt::MARKER);
    if let Some(summary) = thread.checkpoint_summary.as_ref().filter(|_| fresh) {
        blocks.push(format!("Previous thread checkpoint:\n{summary}"));
    }
    if let Some(sess) = target_sess {
        let last_seq = sess.last_message_seq.unwrap_or(0);
        let delta: Vec<&MessageRow> = recent_msgs
            .iter()
            .filter(|m| m.seq > last_seq && !visible(&m.content).is_empty())
            .collect();
        if !delta.is_empty() {
            let mut txt = String::from("[Delta Handshake — các tin bạn chưa thấy]\n");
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
            .filter(|m| !visible(&m.content).is_empty())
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
    let slash_items = || slash::discover_slash_items(config, thread.workspace_id.as_deref(), Some(target_cli));
    if let Some(hint) = local_skill_hints(thread.is_remote_run, user_prompt, slash_items) {
        blocks.push(hint);
    }
    // Tin bắt đầu bằng "/" bị CLI coi là lệnh của nó, nên vẫn bọc dù không kèm ngữ cảnh.
    if blocks.is_empty() && !user_prompt.starts_with('/') {
        return (user_prompt.to_string(), None);
    }
    // Phiên agy, codex mới lấy dòng đầu làm tên hội thoại; claude đã có `-n`.
    if target_sess.is_none() && target_cli != "claude" {
        blocks.insert(0, title::line(thread, user_prompt));
    }
    blocks.push(format!("[Yêu cầu hiện tại]\n{user_prompt}"));
    (blocks.join("\n\n"), handoff)
}

/// Lượt từ máy khác không được kích hoạt skill trên máy này bằng `/slug`.
pub fn local_skill_hints(remote: bool, prompt: &str, items: impl FnOnce() -> Vec<slash::SlashItem>) -> Option<String> {
    if remote { return None; }
    slash::extract_slash_skill_hints(prompt, &items())
}

fn format_msg(m: &MessageRow, max_chars: usize) -> String {
    let who = m.cli.as_deref().unwrap_or(&m.role);
    let snippet: String = visible(&m.content).chars().take(max_chars).collect();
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
