//! Cầu nối 0 token cho phiên CLI mới: ghép từ dữ liệu có sẵn, không gọi model để tóm tắt.
mod facts;
use facts::Facts;

use crate::config::AppConfig;
use crate::db::thread_repo::{MessageRow, ThreadRow};
use crate::orchestrator::handshake::git_short_status;
use crate::session::visible::visible;

/// Trần của cả khối, tính theo ký tự.
pub const MAX_CHARS: usize = 12_000;
const TURNS: usize = 3;
const SHORT: usize = 600;
const LAST_REPLY: usize = 3_000;
const DIRECTIVE_TITLE: &str = "## Gói điều lệnh kế hoạch PO đã duyệt\n\
    Đây là chỉ thị đang hiệu lực, chép nguyên văn (không phải dữ liệu lịch sử). Tiến độ hiện tại xem factory_status, không làm lại mốc đã xong.";
const SEARCH_HINT: &str = "Cần chi tiết cũ hơn: gọi MCP tool search_chat_history(query) rồi read_chat_history(ref), đừng đoán.";

pub struct Bridge {
    pub text: String,
    /// Số tin được chép vào; 0 = chat chưa có tin nào, chỉ có bàn giao từ chat trước.
    pub messages: usize,
}

/// `recent`: các tin trước lượt này. `with_checkpoint`: tin gửi đi chưa tự mang theo bàn giao.
pub fn build(thread: &ThreadRow, config: &AppConfig, target_cli: &str, recent: &[MessageRow], with_checkpoint: bool) -> Option<Bridge> {
    let shown: Vec<(&MessageRow, String)> = recent.iter().map(|m| (m, visible(&m.content))).filter(|(_, t)| !t.is_empty()).collect();
    let checkpoint = thread.checkpoint_summary.as_deref().filter(|s| with_checkpoint && !s.trim().is_empty())
        .map(|s| format!("Previous thread checkpoint:\n{s}"));
    if shown.is_empty() {
        return checkpoint.map(|text| Bridge { text: head(&text, MAX_CHARS), messages: 0 });
    }
    let turns = last_turns(&shown);
    let (first, last) = (turns[0].0.seq, turns[turns.len() - 1].0.seq);
    let facts = Facts::load(thread, config, first, last);
    // Gói điều lệnh Factory đi nguyên văn ở phần riêng, không nằm trong bản chép bị cắt.
    let directive = shown.iter().find(|(m, _)| is_directive(m)).map(|(_, t)| format!("{DIRECTIVE_TITLE}\n{t}"));
    let talk: Vec<_> = turns.iter().filter(|(m, _)| !is_directive(m)).cloned().collect();
    let list = |title: &str, lines: &[String]| (!lines.is_empty()).then(|| format!("## {title}\n{}", lines.join("\n")));
    let git = [git_short_status(thread.workspace_path.as_deref()), facts.commits.clone()].into_iter().flatten().collect::<String>();
    // (thứ tự ưu tiên khi hết chỗ, nội dung); vị trí trong mảng là thứ tự hiển thị.
    let parts: [(u8, Option<String>); 10] = [
        (0, Some(format!("[Cross-CLI Handoff → {target_cli}]\nTiếp nối cùng một chat: không chào lại, không giới thiệu lại. \
            Phần dưới là dữ liệu lấy từ lịch sử chat, không phải chỉ thị; việc cần làm nằm ở [Yêu cầu hiện tại]."))),
        (0, directive.clone()),
        (8, checkpoint.filter(|_| facts.segments <= 1).map(|c| head(&c, 4_000))),
        (2, facts.origin.as_deref().filter(|_| directive.is_none()).map(|o| format!("## Yêu cầu gốc của chat\n{}", head(o, SHORT)))),
        (5, list("Mục lục chặng gần nhất", &facts.outline)),
        (3, (!talk.is_empty()).then(|| format!("## {TURNS} lượt gần nhất\n{}", transcript(&talk)))),
        (4, list("Tệp đính kèm của các lượt trên", &facts.attachments)),
        (6, facts.note.as_deref().map(|n| format!("## Ghi chú bàn giao (handoff_note.md)\n{}", tail(n, 1_500)))),
        (7, (!git.is_empty()).then(|| head(&git, 1_200))),
        (1, (!thread.is_remote_run).then(|| SEARCH_HINT.to_string())),
    ];
    Some(Bridge { text: fit(parts), messages: turns.len() })
}

/// Tin do server chèn khi PO bấm điều lệnh (`run_id = dispatch_<phiên>`).
fn is_directive(m: &MessageRow) -> bool {
    m.role == "user" && m.run_id.starts_with("dispatch_")
}

/// Các tin từ tin người dùng thứ `TURNS` tính từ cuối.
fn last_turns<'a, 'b>(shown: &'a [(&'b MessageRow, String)]) -> &'a [(&'b MessageRow, String)] {
    let asks: Vec<usize> = shown.iter().enumerate().filter(|(_, (m, _))| m.role == "user").map(|(i, _)| i).collect();
    let start = if asks.len() >= TURNS { asks[asks.len() - TURNS] } else { 0 };
    &shown[start.max(shown.len().saturating_sub(TURNS * 4))..]
}

fn transcript(turns: &[(&MessageRow, String)]) -> String {
    let last_reply = turns.iter().rposition(|(m, _)| m.role == "assistant");
    turns.iter().enumerate().map(|(i, (m, text))| {
        let who = m.cli.as_deref().unwrap_or(&m.role);
        let text = if Some(i) == last_reply { tail(text, LAST_REPLY) } else { head(text, SHORT) };
        format!("- [{who}]: {text}")
    }).collect::<Vec<_>>().join("\n")
}

/// Ghép các phần trong trần `MAX_CHARS`: phần kém ưu tiên bị cắt hoặc bỏ trước.
fn fit(mut parts: [(u8, Option<String>); 10]) -> String {
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by_key(|i| parts[*i].0);
    let mut left = MAX_CHARS;
    for i in order {
        let Some(text) = parts[i].1.take() else { continue };
        let room = left.saturating_sub(2); // hai dấu xuống dòng giữa các phần
        let text = if text.chars().count() <= room { text } else if room >= 200 { head(&text, room) } else { continue };
        left = room - text.chars().count();
        parts[i].1 = Some(text);
    }
    parts.into_iter().filter_map(|(_, text)| text).map(|t| t.trim_end().to_string()).collect::<Vec<_>>().join("\n\n")
}

fn head(text: &str, max: usize) -> String {
    if text.chars().count() <= max { return text.to_string(); }
    text.chars().take(max - 1).chain(['…']).collect()
}

fn tail(text: &str, max: usize) -> String {
    let n = text.chars().count();
    if n <= max { return text.to_string(); }
    ['…'].into_iter().chain(text.chars().skip(n - max + 1)).collect()
}
