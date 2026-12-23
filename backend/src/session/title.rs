//! Tên hội thoại: agy và codex lấy dòng đầu của tin đầu tiên làm tên.

use crate::db::thread_repo::ThreadRow;

const MAX: usize = 80;
const UNTITLED: &str = "Hội thoại mới";

/// `[dự án] tên thread`, một dòng. Thread đã có tiền tố `[…]` thì giữ nguyên.
pub fn line(thread: &ThreadRow, request: &str) -> String {
    let name = thread.title.trim();
    let name = if name.is_empty() || name == UNTITLED { request.trim() } else { name };
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX).collect();
    if name.starts_with('[') { return name; }
    format!("[{}] {name}", thread.workspace_id.as_deref().filter(|w| !w.is_empty()).unwrap_or("Cascade"))
}

/// Tên chat tiếp nối giữ nguyên tên gốc: trim khoảng trắng, cắt mọi hậu tố cũ
/// `" (Tiếp nối)"` hoặc `" (phần N)"` (N là số nguyên) ở cuối tên.
pub fn next_part(title: &str) -> String {
    let mut name = title.trim();
    loop {
        let numbered = name.strip_suffix(')').and_then(|t| t.rsplit_once(" (phần "))
            .filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            .map(|(base, _)| base);
        match name.strip_suffix(" (Tiếp nối)").or(numbered) {
            Some(base) => name = base.trim_end(),
            None => return name.to_string(),
        }
    }
}
