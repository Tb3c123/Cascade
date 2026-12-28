//! Thao tác ghi lên repo kit: chỉ fast-forward, không commit, không push.

use super::{git, KitStatus};
use crate::config::AppConfig;
use std::path::Path;
use tokio::sync::Mutex;

/// Một lượt kiểm tra/cập nhật tại một thời điểm.
pub(super) static WRITE: Mutex<()> = Mutex::const_new(());

/// Tệp đang sửa trên máy mà bản mới cũng đổi.
pub(super) fn clashes(s: &KitStatus) -> Vec<&str> {
    s.local_changes.iter()
        .filter(|l| s.incoming_files.iter().any(|i| i.path == l.path))
        .map(|l| l.path.as_str()).collect()
}

/// Chỉ tự kéo repo dành riêng cho kit (kit là gốc repo) hoặc kit có tệp đánh dấu `.cascade-kit`.
pub(super) fn managed(config: &AppConfig, s: &KitStatus) -> bool {
    s.kit_prefix.is_empty() || config.shared_dir.join(".cascade-kit").is_file()
}

/// `--no-overwrite-ignore`: không đè tệp bị .gitignore che mà bản mới lại theo dõi.
pub(super) async fn fast_forward(config: &AppConfig, repo: &Path) -> Result<(), String> {
    git(config, repo, &["merge", "--ff-only", "--no-overwrite-ignore", "@{u}"], 60).await.map(drop)
}
