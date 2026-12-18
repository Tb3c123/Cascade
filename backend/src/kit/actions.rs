//! Cập nhật kit từ GitHub (chỉ fast-forward) và commit thay đổi trong phạm vi kit.

use super::{git, in_kit, status, Change, KitStatus};
use crate::config::AppConfig;
use crate::error::AppError;
use serde::Serialize;
use std::path::Path;
use tokio::sync::Mutex;

/// Một thao tác ghi tại một thời điểm, tránh pull và commit chồng lên nhau.
static WRITE: Mutex<()> = Mutex::const_new(());

#[derive(Debug, Serialize)]
pub struct UpdateResult { pub updated: bool, pub from: String, pub to: String, pub files: usize }

#[derive(Debug, Serialize)]
pub struct CommitResult { pub commit: String, pub files: usize, pub pushed: bool, pub push_error: Option<String> }

/// Kiểm tra trước khi pull; trả lý do từ chối nếu không an toàn.
pub fn update_blocker(s: &KitStatus) -> Option<String> {
    if let Some(e) = &s.fetch_error {
        return Some(format!("Không lấy được thay đổi từ GitHub: {e}"));
    }
    if s.upstream.is_none() {
        return Some(format!("Nhánh {} không theo dõi nhánh nào trên GitHub.", s.branch));
    }
    if s.ahead > 0 && s.behind > 0 {
        return Some(format!(
            "Máy có {} commit chưa đẩy lên, GitHub có {} commit mới: hai bên đã rẽ nhánh. Cascade không tự gộp, cần xử lý tay.",
            s.ahead, s.behind));
    }
    let clash: Vec<&str> = s.local_changes.iter()
        .filter(|l| s.incoming_files.iter().any(|i| i.path == l.path))
        .map(|l| l.path.as_str()).collect();
    if !clash.is_empty() {
        return Some(format!("Các tệp đang sửa trên máy cũng có thay đổi mới trên GitHub: {}. Commit hoặc bỏ phần sửa trước.", clash.join(", ")));
    }
    None
}

pub async fn update(config: &AppConfig) -> Result<UpdateResult, AppError> {
    let _guard = WRITE.lock().await;
    let s = status(config, true).await?;
    if let Some(why) = update_blocker(&s) {
        return Err(AppError::Conflict(why));
    }
    if s.behind == 0 {
        return Ok(UpdateResult { updated: false, from: s.head.clone(), to: s.head, files: 0 });
    }
    let repo = Path::new(&s.repo_dir);
    git(config, repo, &["merge", "--ff-only", "@{u}"], 60).await
        .map_err(|e| AppError::Conflict(format!("Không cập nhật được: {e}")))?;
    let to = git(config, repo, &["rev-parse", "--short", "HEAD"], 10).await.unwrap_or_default();
    Ok(UpdateResult { updated: true, from: s.head, to, files: s.incoming_files.len() })
}

/// Tệp không bao giờ được đưa lên repo, kể cả khi lỡ bỏ khỏi .gitignore.
fn forbidden(prefix: &str, c: &Change) -> bool {
    let rel = c.path.strip_prefix(prefix).unwrap_or(&c.path).trim_start_matches('/');
    let name = rel.rsplit('/').next().unwrap_or(rel);
    rel.starts_with("git/") || rel == "memory/USER.md" || name.starts_with(".env") || name.contains("credentials")
}

pub async fn commit(config: &AppConfig, message: &str, push: bool) -> Result<CommitResult, AppError> {
    let message = message.trim();
    if message.is_empty() || message.chars().count() > 200 {
        return Err(AppError::BadRequest("Nội dung commit phải có, tối đa 200 ký tự.".into()));
    }
    let _guard = WRITE.lock().await;
    let s = status(config, true).await?;
    let mine: Vec<&Change> = s.local_changes.iter().filter(|c| in_kit(&s.kit_prefix, &c.path)).collect();
    if mine.is_empty() {
        return Err(AppError::BadRequest("Kit không có thay đổi nào để commit.".into()));
    }
    let bad: Vec<&str> = mine.iter().filter(|c| forbidden(&s.kit_prefix, c)).map(|c| c.path.as_str()).collect();
    if !bad.is_empty() {
        return Err(AppError::BadRequest(format!("Không commit tệp riêng tư: {}.", bad.join(", "))));
    }
    if push && s.behind > 0 {
        return Err(AppError::Conflict(format!("GitHub có {} commit mới. Bấm Cập nhật trước rồi commit.", s.behind)));
    }
    let repo = Path::new(&s.repo_dir);
    let spec = if s.kit_prefix.is_empty() { ".".to_string() } else { s.kit_prefix.clone() };
    git(config, repo, &["add", "-A", "--", &spec], 30).await.map_err(AppError::Internal)?;
    // Chỉ commit trong kit; tệp ngoài kit đã stage (nếu có) vẫn giữ nguyên.
    git(config, repo, &["commit", "-q", "-m", message, "--", &spec], 30).await
        .map_err(|e| AppError::Conflict(format!("Không commit được: {e}")))?;
    let commit = git(config, repo, &["rev-parse", "--short", "HEAD"], 10).await.unwrap_or_default();
    let push_error = if push { git(config, repo, &["push", "--quiet", "origin", "HEAD"], 90).await.err() } else { None };
    Ok(CommitResult { commit, files: mine.len(), pushed: push && push_error.is_none(), push_error })
}
