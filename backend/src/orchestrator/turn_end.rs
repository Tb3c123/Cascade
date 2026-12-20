//! Xử lý cuối lượt chạy thành công: thẻ câu hỏi, thẻ SubAgent, ngữ cảnh workspace và nhắc báo cáo.
//! Nhắc báo cáo: lượt chạy có commit mới mà không có tệp `.ai/*.html` nào mới sửa thì gắn thẻ
//! `[CASCADE_NO_REPORT]` vào tin trả lời; giao diện hiện thẻ "Chưa có báo cáo" kèm nút Viết báo cáo.
//! Áp dụng như nhau cho cả 3 CLI vì Cascade chỉ nhìn git và thư mục `.ai/`.

use crate::runner::stream::RunChannel;
use crate::error::AppError;
use crate::state::AppState;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::json;
use std::path::Path;
use std::time::SystemTime;
use tokio::process::Command;

pub const TAG_OPEN: &str = "[CASCADE_NO_REPORT]";
pub const TAG_CLOSE: &str = "[/CASCADE_NO_REPORT]";

pub struct Snapshot {
    head: Option<String>,
    started: SystemTime,
}

async fn git(cwd: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").arg("-C").arg(cwd).args(args).output().await.ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub async fn snapshot(cwd: &Path) -> Snapshot {
    Snapshot { head: git(cwd, &["rev-parse", "HEAD"]).await, started: SystemTime::now() }
}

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

/// Nội dung cuối cùng của tin trả lời khi lượt chạy xong bình thường.
#[allow(clippy::too_many_arguments)]
pub async fn complete_text(
    st: &AppState, ch: &RunChannel, workspace_id: Option<&str>, cli: &str, msg_id: &str, run_id: &str,
    mut text: String, snap: Option<&Snapshot>, cwd: &Path,
) -> String {
    if let Some(q) = ch.take_question() { crate::runner::question::append_tag(&mut text, &q); }
    text = crate::runner::question::normalize_content(&text);
    if let Some((_, q)) = crate::runner::question::find_in_text(&text) {
        ch.emit("question", json!({ "message_id": msg_id, "cli": cli, "question": q }), run_id);
    }
    let workers = ch.snapshot_workers();
    if !workers.is_empty() { text.push_str(&format!("\n[CASCADE_WORKERS]{}[/CASCADE_WORKERS]", json!(workers))); }
    crate::orchestrator::context_bridge::append_workspace_context(&st.config, workspace_id, cli, &text);
    if let Some(s) = snap { tag_if_missing(cwd, s, &mut text).await; }
    text
}
