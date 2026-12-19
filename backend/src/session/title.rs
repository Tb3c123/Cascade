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

/// Tên chat tiếp nối: "X" → "X (phần 2)" → "X (phần 3)". "(Tiếp nối)" của bản cũ tính là phần 2.
pub fn next_part(title: &str) -> String {
    let title = title.trim();
    if let Some(base) = title.strip_suffix(" (Tiếp nối)") {
        return format!("{} (phần 3)", base.trim_end_matches(" (Tiếp nối)"));
    }
    let numbered = title.strip_suffix(')').and_then(|t| t.rsplit_once(" (phần "))
        .and_then(|(base, n)| Some((base, n.parse::<u32>().ok()?)));
    match numbered {
        Some((base, n)) => format!("{base} (phần {})", n.saturating_add(1)),
        None => format!("{title} (phần 2)"),
    }
}
