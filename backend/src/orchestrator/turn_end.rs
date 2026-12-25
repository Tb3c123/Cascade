//! Xử lý cuối lượt chạy thành công: thẻ câu hỏi, thẻ SubAgent, ngữ cảnh workspace và nhắc báo cáo.
//! Nhắc báo cáo: lượt chạy có commit mới mà không có tệp `.ai/*.html` nào mới sửa thì gắn thẻ
//! `[CASCADE_NO_REPORT]` vào tin trả lời; giao diện hiện thẻ "Chưa có báo cáo" kèm nút Viết báo cáo.
//! Áp dụng như nhau cho cả 3 CLI vì Cascade chỉ nhìn git và thư mục `.ai/`.

use crate::db::{thread_repo::ThreadRow, worker_cleanup::cancel_running};
use crate::runner::stream::RunChannel;
use crate::error::AppError;
use crate::state::AppState;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::json;
use std::collections::BTreeSet;
use std::path::Path;
use std::time::SystemTime;
use tokio::process::Command;

pub const TAG_OPEN: &str = "[CASCADE_NO_REPORT]";
pub const TAG_CLOSE: &str = "[/CASCADE_NO_REPORT]";
pub const SOLO_OPEN: &str = "[CASCADE_SOLO]";
pub const SOLO_CLOSE: &str = "[/CASCADE_SOLO]";
/// Từ số tệp mã này mà không có worker nào thì coi là tự làm việc lớn.
const SOLO_MIN_FILES: usize = 6;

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

fn is_code_file(path: &str) -> bool {
    let mut parts = path.split('/').rev();
    let name = parts.next().unwrap_or("");
    !(name == "CHANGELOG.md" || name == "package-lock.json" || name.ends_with(".lock"))
        && !parts.any(|dir| dir == ".ai" || dir == "docs")
}

/// Số tệp mã đổi trong lượt: đã commit từ đầu lượt, cộng tệp chưa commit được sửa trong lượt
/// (lọc theo giờ sửa để không tính phần dở dang có từ trước).
pub async fn changed_code_files(cwd: &Path, snap: &Snapshot) -> usize {
    let Some(before) = snap.head.as_deref() else { return 0 };
    let lines = |out: Option<String>| out.unwrap_or_default().lines().map(str::to_string).collect::<Vec<_>>();
    let range = format!("{before}..HEAD");
    let diff = ["-c", "core.quotepath=false", "diff", "--name-only", "--relative"];
    let mut files: BTreeSet<String> = lines(git(cwd, &[&diff[..], &[range.as_str()]].concat()).await).into_iter().collect();
    let mut dirty = lines(git(cwd, &[&diff[..], &["HEAD"]].concat()).await);
    dirty.extend(lines(git(cwd, &["-c", "core.quotepath=false", "ls-files", "--others", "--exclude-standard"]).await));
    files.extend(dirty.into_iter().filter(|f| {
        std::fs::metadata(cwd.join(f)).and_then(|m| m.modified()).is_ok_and(|t| t >= snap.started)
    }));
    files.iter().filter(|f| is_code_file(f)).count()
}

pub async fn tag_if_solo(cwd: &Path, snap: &Snapshot, text: &mut String) {
    let n = changed_code_files(cwd, snap).await;
    if n >= SOLO_MIN_FILES {
        text.push_str(&format!("\n{SOLO_OPEN}{{\"files\":{n}}}{SOLO_CLOSE}"));
    }
}

/// Lượt bị Dừng vẫn giữ thẻ worker; worker chưa kịp báo về được ghi là đã dừng.
pub fn append_stopped_workers(ch: &RunChannel, text: &mut String) {
    let mut workers = ch.snapshot_workers();
    for w in workers.iter_mut().filter(|w| w["status"] == "running") { w["status"] = json!("cancelled"); }
    if !workers.is_empty() { text.push_str(&format!("\n[CASCADE_WORKERS]{}[/CASCADE_WORKERS]", json!(workers))); }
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
    if !workers.is_empty() { text.push_str(&format!("\n[CASCADE_WORKERS]{}[/CASCADE_WORKERS]", json!(workers))); }
    // Trả lời của Run từ máy khác không được ghi vào ngữ cảnh mà các chat tin cậy sẽ đọc.
    if !thread.is_remote_run { crate::orchestrator::context_bridge::append_workspace_context(&st.config, thread.workspace_id.as_deref(), cli, &text); }
    if let Some(s) = snap {
        tag_if_missing(cwd, s, &mut text).await;
        if workers.is_empty() { tag_if_solo(cwd, s, &mut text).await; }
    }
    text
}
