//! Prompt bàn giao: lấy khối `~~~handoff` do CLI viết, hoặc ghép bản dự phòng không cần model.
use crate::db::thread_repo::{MessageRow, ThreadRow};
use crate::orchestrator::handshake::git_short_status;
use crate::session::visible::visible;

/// Dòng đầu của mọi prompt; handshake thấy nó thì không chèn lại tóm tắt.
pub const MARKER: &str = "[Bàn giao Cascade]";
/// Tiền tố của yêu cầu do nút Wrap-up gửi (khớp `frontend/src/shared/handoffPrompt.ts`).
pub const REQUEST_PREFIX: &str = "[Wrap-up]";
const MAX_LINES: usize = 60;

/// Khối bàn giao trong câu trả lời cuối, chỉ khi đó là lời đáp cho yêu cầu Wrap-up.
pub fn from_reply(recent: &[MessageRow]) -> Option<String> {
    let [.., ask, reply] = recent else { return None };
    if reply.role != "assistant" || reply.status != "complete" || !ask.content.starts_with(REQUEST_PREFIX) {
        return None;
    }
    let content = visible(&reply.content);
    let mut lines = content.lines().skip_while(|l| l.trim() != "~~~handoff");
    lines.next()?;
    let mut body = Vec::new();
    for line in lines {
        if line.trim() == "~~~" {
            let text = body.join("\n");
            return (!text.trim().is_empty()).then(|| finish(text.trim()));
        }
        body.push(line);
    }
    None
}

pub fn fallback(thread: &ThreadRow, recent: &[MessageRow], note: &str) -> String {
    let mut out = vec![format!("Làm tiếp hội thoại \"{}\". Trả lời tiếng Việt, giờ VN.", thread.title.replace(['\n', '\r'], " "))];
    if let Some(dir) = &thread.workspace_path {
        out.push(format!("Thư mục: {dir}"));
    }
    if !note.trim().is_empty() {
        out.push(format!("\nGhi chú bàn giao:\n{}", tail(note, 2000)));
    }
    let own = |m: &&MessageRow| !visible(&m.content).is_empty() && !m.content.starts_with(REQUEST_PREFIX);
    let last = |role: &str| recent.iter().rev().filter(own).find(|m| m.role == role);
    if let Some(m) = last("user") {
        out.push(format!("\nYêu cầu gần nhất:\n{}", tail(&visible(&m.content), 800)));
    }
    if let Some(m) = last("assistant") {
        out.push(format!("\nPhần cuối câu trả lời gần nhất:\n{}", tail(&visible(&m.content), 2000)));
    }
    if recent.is_empty() {
        if let Some(prev) = &thread.checkpoint_summary {
            out.push(format!("\n{}", prev.trim_start_matches(MARKER).trim()));
        }
    }
    if let Some(status) = git_short_status(thread.workspace_path.as_deref()) {
        out.push(format!("\n{}", status.trim_end()));
    }
    finish(&out.join("\n"))
}

fn tail(text: &str, max: usize) -> String {
    let text = text.trim();
    let skip = text.chars().count().saturating_sub(max);
    text.chars().skip(skip).collect()
}

fn finish(body: &str) -> String {
    let lines: Vec<&str> = body.lines().take(MAX_LINES).collect();
    format!("{MARKER}\n{}", lines.join("\n"))
}
