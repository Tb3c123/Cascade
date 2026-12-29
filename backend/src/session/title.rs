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
