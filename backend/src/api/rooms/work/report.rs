//! Lấy `.ai/REPORT-*.html` mà Agent nhắc tới, đóng gói và làm sạch để lưu bền.
use super::super::input::new_id;
use crate::api::integrations::share::{pack, sanitize_html};
use crate::auth::unix_now;
use crate::config::AppConfig;
use crate::db::rooms::work::artifacts::{self, NewArtifact};
use crate::db::rooms::work::runs::Run;
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::linked_ws::LinkedWorkspace;
use std::path::{Path, PathBuf};

const MAX_HTML: usize = 4 * 1024 * 1024;

/// Đường dẫn báo cáo được nhắc sau cùng trong câu trả lời.
fn mentioned(content: &str) -> Option<&str> {
    let stop = |c: char| c.is_whitespace() || "\"'`()[]<>*,;|".contains(c);
    content.split(stop).rev().find_map(|word| {
        let start = word.find(".ai/REPORT-")?;
        let end = start + word[start..].find(".html")? + ".html".len();
        Some(word[..end].trim_start_matches("file://"))
    })
}

/// Chỉ nhận tệp thật nằm trong `.ai/` của thư mục làm việc (chặn `..` và symlink ra ngoài).
fn resolve(cwd: &Path, raw: &str) -> Option<PathBuf> {
    let root = cwd.canonicalize().ok()?;
    let ai = root.join(".ai").canonicalize().ok().filter(|d| d.starts_with(&root))?;
    let file = root.join(raw).canonicalize().ok()?;
    let name = file.file_name()?.to_str()?;
    (file.starts_with(&ai) && name.starts_with("REPORT-") && name.ends_with(".html")).then_some(file)
}

fn build(config: &AppConfig, mut linked: Vec<LinkedWorkspace>, cwd: PathBuf, file: &Path) -> Result<String, AppError> {
    // Worktree nằm ngoài Workspace gốc nên khai thêm làm vùng được đọc.
    linked.push(LinkedWorkspace { id: String::new(), name: String::new(), dir: cwd, created_at: 0, ignore_manifest: false });
    let html = sanitize_html(&pack(config, &linked, &file.to_string_lossy(), None)?);
    if html.len() > MAX_HTML {
        return Err(AppError::PayloadTooLarge("Báo cáo vượt quá 4 MB.".into()));
    }
    Ok(html)
}

/// `(tên tệp, HTML đã làm sạch)` của báo cáo được nhắc trong câu trả lời, nếu đọc được.
pub(crate) async fn read(st: &AppState, cwd: &str, content: &str) -> Result<Option<(String, String)>, AppError> {
    if cwd.is_empty() { return Ok(None); }
    let cwd = PathBuf::from(cwd);
    let Some(file) = mentioned(content).and_then(|raw| resolve(&cwd, raw)) else { return Ok(None) };
    let title = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let linked = st.db.run(crate::storage::linked_ws::list).await?;
    let config = st.config.clone();
    let html = tokio::task::spawn_blocking(move || build(&config, linked, cwd, &file))
        .await
        .map_err(|e| AppError::Internal(format!("đóng gói báo cáo: {e}")))??;
    Ok(Some((title, html)))
}

/// Trả mã artifact, hoặc chuỗi rỗng khi câu trả lời không có báo cáo nào đọc được.
pub async fn capture(st: &AppState, run: &Run, cwd: &str, content: &str) -> Result<String, AppError> {
    let Some((title, html)) = read(st, cwd, content).await? else { return Ok(String::new()) };
    let (id, run) = (new_id("art")?, run.clone());
    let saved = id.clone();
    st.db
        .run(move |c| {
            let a = NewArtifact { id: &saved, room_id: &run.room_id, issue_id: &run.issue_id, run_id: &run.id, title: &title, html: &html };
            artifacts::insert(c, &a, unix_now())
        })
        .await?;
    Ok(id)
}
