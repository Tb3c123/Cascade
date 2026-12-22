//! Prompt bàn giao: lấy khối `~~~handoff` do CLI viết, hoặc ghép bản dự phòng không cần model.
use crate::db::thread_repo::{MessageRow, ThreadRow};
use crate::orchestrator::handshake::git_short_status;
use crate::session::visible::visible;

/// Dòng đầu của mọi prompt; handshake thấy nó thì không chèn lại tóm tắt.
pub const MARKER: &str = "[Bàn giao Cascade]";
/// Tiền tố của yêu cầu do nút Wrap-up gửi (khớp `frontend/src/shared/handoffPrompt.ts`).
pub const REQUEST_PREFIX: &str = "[Wrap-up]";
/// Tính cả dòng `MARKER`.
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

/// Bản ghép sẵn của "Chat mới (0 token)": không gọi model. Mỗi phần có hạn mức dòng riêng
/// để phần dài không đẩy `git status` ở cuối ra ngoài giới hạn chung.
pub fn fallback(thread: &ThreadRow, recent: &[MessageRow], note: &str) -> String {
    let mut out = vec![format!("Làm tiếp hội thoại \"{}\". Trả lời tiếng Việt, giờ VN.", thread.title.replace(['\n', '\r'], " "))];
    if let Some(dir) = &thread.workspace_path {
        out.push(format!("Thư mục: {dir}"));
    }
    let mut section = |name: &str, text: &str, chars: usize, lines: usize| {
        let body = tail_lines(&tail(text, chars), lines);
        if !body.is_empty() { out.push(format!("\n## {name}\n{body}")); }
    };
    let own = |m: &&MessageRow| !visible(&m.content).is_empty() && !m.content.starts_with(REQUEST_PREFIX);
    let last = |role: &str| recent.iter().rev().filter(own).find(|m| m.role == role).map(|m| visible(&m.content));
    section("Yêu cầu gần nhất", &last("user").unwrap_or_default(), 800, 8);
    section("Phần cuối câu trả lời gần nhất", &last("assistant").unwrap_or_default(), 2000, 14);
    section("Ghi chú bàn giao (handoff_note.md)", note, 2000, 12);
    if recent.is_empty() {
        let prev = thread.checkpoint_summary.as_deref().unwrap_or_default();
        section("Bàn giao trước đó", prev.trim_start_matches(MARKER), 4000, 24);
    }
    let git = git_short_status(thread.workspace_path.as_deref()).unwrap_or_default();
    section("Tệp đang sửa (git status --short)", git.trim_start_matches("Git status:\n").trim_end(), 2000, 12);
    finish(&out.join("\n"))
}

/// Giữ các dòng cuối, bỏ dòng trống để hạn mức dành cho nội dung.
fn tail_lines(text: &str, max: usize) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(max)..].join("\n")
}

fn tail(text: &str, max: usize) -> String {
    let text = text.trim();
    let skip = text.chars().count().saturating_sub(max);
    text.chars().skip(skip).collect()
}

fn finish(body: &str) -> String {
    let lines: Vec<&str> = body.lines().take(MAX_LINES - 1).collect();
    format!("{MARKER}\n{}", lines.join("\n"))
}
