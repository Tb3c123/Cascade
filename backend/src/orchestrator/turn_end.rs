//! Xử lý cuối lượt chạy thành công: thẻ câu hỏi, thẻ SubAgent, ngữ cảnh workspace và nhắc báo cáo.
//! Nhắc báo cáo: lượt chạy có commit mới mà không có tệp `.ai/*.html` nào mới sửa thì gắn thẻ
//! `[CASCADE_NO_REPORT]` vào tin trả lời; giao diện hiện thẻ "Chưa có báo cáo" kèm nút Viết báo cáo.
//! Áp dụng như nhau cho cả 3 CLI vì Cascade chỉ nhìn git và thư mục `.ai/`.

use crate::db::{thread_repo::ThreadRow, worker_cleanup::{cancel_running, format_workers_block}};
use crate::auth::unix_now;
use crate::runner::{stream::RunChannel, workers::close_timing};
use crate::error::AppError;
use crate::history::segments;
use crate::state::AppState;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::json;
use std::path::Path;
use std::time::SystemTime;

mod changes;
use changes::{code_files, git, new_commits};
pub use changes::{snapshot, Snapshot};

pub const TAG_OPEN: &str = "[CASCADE_NO_REPORT]";
pub const TAG_CLOSE: &str = "[/CASCADE_NO_REPORT]";
pub const SOLO_OPEN: &str = "[CASCADE_SOLO]";
pub const SOLO_CLOSE: &str = "[/CASCADE_SOLO]";
/// Từ số tệp mã này mà không có worker nào thì coi là tự làm việc lớn.
const SOLO_MIN_FILES: usize = 6;

/// Chụp HEAD đầu lượt và lưu vào thread để tab Review xem được diff "Lượt này".
pub async fn snapshot_saved(st: &AppState, thread_id: &str, cwd: &Path) -> Snapshot {
    let snap = snapshot(cwd).await;
    let (t, head) = (thread_id.to_string(), snap.head.clone());
    let _ = st.db.run(move |c| save_base(c, &t, head.as_deref())).await;
    snap
}

fn save_base(conn: &Connection, thread_id: &str, head: Option<&str>) -> Result<(), AppError> {
    conn.execute("UPDATE threads SET turn_base_head = ?2 WHERE id = ?1", params![thread_id, head])
        .map(|_| ())
        .map_err(|e| AppError::Internal(format!("save turn base: {e}")))
}

pub fn base_head(conn: &Connection, thread_id: &str) -> Result<Option<String>, AppError> {
    conn.query_row("SELECT turn_base_head FROM threads WHERE id = ?1", [thread_id], |r| r.get(0))
        .optional()
        .map(Option::flatten)
        .map_err(|e| AppError::Internal(format!("read turn base: {e}")))
}

/// Có tệp `.ai/**/*.html` sửa từ lúc bắt đầu lượt không.
fn has_new_html(dir: &Path, since: SystemTime) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else { return false };
    entries.flatten().any(|e| {
        let p = e.path();
        if p.is_dir() {
            return has_new_html(&p, since);
        }
        let html = p.extension().is_some_and(|x| x == "html");
        html && e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t >= since)
    })
}

/// Số commit mới nếu thiếu báo cáo; `None` khi không có commit mới hoặc đã có HTML mới.
pub async fn missing_report(cwd: &Path, snap: &Snapshot) -> Option<u64> {
    let before = snap.head.as_deref()?;
    let now = git(cwd, &["rev-parse", "HEAD"]).await?;
    if now == before || has_new_html(&cwd.join(".ai"), snap.started) {
        return None;
    }
    let range = format!("{before}..{now}");
    let n = git(cwd, &["rev-list", "--count", &range]).await.and_then(|s| s.parse().ok()).unwrap_or(1);
    (n > 0).then_some(n)
}

pub async fn tag_if_missing(cwd: &Path, snap: &Snapshot, text: &mut String) {
    if let Some(n) = missing_report(cwd, snap).await {
        text.push_str(&format!("\n{TAG_OPEN}{{\"commits\":{n}}}{TAG_CLOSE}"));
    }
}

/// Gắn thẻ khi tự làm việc lớn; trả danh sách tệp mã đã đổi để nơi gọi dùng lại.
pub async fn tag_if_solo(cwd: &Path, snap: &Snapshot, text: &mut String) -> Vec<String> {
    let files = code_files(cwd, snap).await;
    if files.len() >= SOLO_MIN_FILES {
        text.push_str(&format!("\n{SOLO_OPEN}{{\"files\":{}}}{SOLO_CLOSE}", files.len()));
    }
    files
}

/// Ghi tệp và commit của lượt vào chặng đang mở; lỗi thì bỏ qua vì chỉ là mục lục.
async fn note_changes(st: &AppState, thread_id: &str, cwd: &Path, snap: &Snapshot, files: Vec<String>) {
    let (tid, commits) = (thread_id.to_string(), new_commits(cwd, snap).await);
    if let Err(e) = st.db.run(move |c| segments::record_changes(c, &tid, &files, &commits)).await {
        tracing::warn!("Không ghi được tệp và commit của chặng: {e}");
    }
}

/// Lượt bị Dừng vẫn giữ thẻ worker; worker chưa kịp báo về được ghi là đã dừng.
pub fn append_stopped_workers(ch: &RunChannel, text: &mut String) {
    let mut workers = ch.snapshot_workers();
    for w in workers.iter_mut().filter(|w| w["status"] == "running") {
        w["status"] = json!("cancelled");
        close_timing(w, Some(unix_now()));
    }
    if !workers.is_empty() { text.push_str(&format!("\n{}", format_workers_block(&workers))); }
}

/// Nội dung cuối cùng của tin trả lời khi lượt chạy xong bình thường.
#[allow(clippy::too_many_arguments)]
pub async fn complete_text(
    st: &AppState, ch: &RunChannel, thread: &ThreadRow, cli: &str, msg_id: &str, run_id: &str,
    mut text: String, snap: Option<&Snapshot>, cwd: &Path,
) -> String {
    if let Some(q) = ch.take_question() { crate::runner::question::append_tag(&mut text, &q); }
    text = crate::runner::question::normalize_content(&text);
    if let Some((_, q)) = crate::runner::question::find_in_text(&text) {
        ch.emit("question", json!({ "message_id": msg_id, "cli": cli, "question": q }), run_id);
    }
    let mut workers = ch.snapshot_workers();
    // Lượt chính đã xong mà worker còn chạy: đóng thẻ và hủy tiến trình mồ côi.
    if cancel_running(&mut workers) > 0 { ch.cancel(); }
    if !workers.is_empty() { text.push_str(&format!("\n{}", format_workers_block(&workers))); }
    // Trả lời của Run từ máy khác không được ghi vào ngữ cảnh mà các chat tin cậy sẽ đọc.
    if !thread.is_remote_run { crate::orchestrator::context_bridge::append_workspace_context(&st.config, thread.workspace_id.as_deref(), cli, &text); }
    if let Some(s) = snap {
        tag_if_missing(cwd, s, &mut text).await;
        let files = if workers.is_empty() { tag_if_solo(cwd, s, &mut text).await } else { code_files(cwd, s).await };
        note_changes(st, &thread.id, cwd, s, files).await;
    }
    text
}
