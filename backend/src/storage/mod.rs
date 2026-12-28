//! Kiểm kê và xoá hội thoại gốc của 3 CLI.

pub mod agy;
pub mod delete;
pub mod inventory;
pub mod lifecycle;
mod lifecycle_claim;
pub mod lifecycle_worker;
pub mod linked_ws;
pub mod maintenance;
pub mod native_cleanup;
pub mod preview;
pub mod protect;
pub mod scan;

use crate::config::AppConfig;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Conversation {
    pub cli: String,
    pub native_id: String,
    pub title: String,
    pub project: Option<String>,
    /// Thư mục làm việc và mọi thư mục/URI khác ghi trong siêu dữ liệu (cho guard OracleAgent).
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub uris: Vec<String>,
    pub modified_at: i64,
    pub bytes: u64,
    /// `None` = không đọc được, không ước đoán.
    pub tokens: Option<i64>,
    /// Ngữ cảnh ở lần gọi model gần nhất; chỉ đo được với claude.
    pub context_tokens: Option<i64>,
    pub thread_id: Option<String>,
    pub thread_title: Option<String>,
    pub from_cascade: bool,
    /// "running" | "recent" (không mở được) | "pinned" (mở được từng mục).
    pub lock: Option<&'static str>,
    #[serde(skip)]
    pub paths: Vec<PathBuf>,
}

/// agy để dữ liệu cạnh `.claude` trong cùng HOME.
pub fn agy_home(config: &AppConfig) -> PathBuf {
    config.claude_home.parent().unwrap_or(Path::new("/root")).join(".gemini/antigravity-cli")
}

pub fn is_uuid(s: &str) -> bool {
    s.len() == 36 && s.bytes().enumerate().all(|(i, b)| match i {
        8 | 13 | 18 | 23 => b == b'-',
        _ => b.is_ascii_hexdigit(),
    })
}

/// Tổng dung lượng, không đi theo symlink.
pub fn size_of(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else { return 0 };
    if meta.is_dir() {
        return fs::read_dir(path).map(|rd| rd.flatten().map(|e| size_of(&e.path())).sum()).unwrap_or(0);
    }
    if meta.is_file() { meta.len() } else { 0 }
}

pub fn mtime(path: &Path) -> i64 {
    fs::metadata(path).and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
}
