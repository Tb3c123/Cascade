//! Quyền `verify` vẫn chạy được lệnh, nên đối chiếu `git status` trước và sau để phát hiện tệp bị sửa.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use tokio::process::Command;

/// Trạng thái kèm cỡ và giờ sửa: bắt được cả tệp đã bẩn từ trước bị sửa tiếp.
type Snapshot = BTreeMap<String, (String, u64, Option<SystemTime>)>;

async fn git(cwd: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").arg("--no-optional-locks").args(args).current_dir(cwd).output().await.ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `None` = không phải repo git.
async fn snapshot(cwd: &Path) -> Option<Snapshot> {
    let root = PathBuf::from(git(cwd, &["rev-parse", "--show-toplevel"]).await?.trim_end_matches('\n'));
    let raw = git(cwd, &["status", "--porcelain", "-z", "--untracked-files=all"]).await?;
    let mut parts = raw.split('\0');
    let mut out = Snapshot::new();
    while let Some(entry) = parts.next() {
        let (Some(code), Some(path)) = (entry.get(..2), entry.get(3..)) else { continue };
        if code.contains(['R', 'C']) { parts.next(); } // tên cũ đi ở mục kế tiếp
        let meta = std::fs::symlink_metadata(root.join(path)).ok();
        let stamp = (meta.as_ref().map_or(0, |m| m.len()), meta.and_then(|m| m.modified().ok()));
        out.insert(path.to_string(), (code.to_string(), stamp.0, stamp.1));
    }
    Some(out)
}

pub struct Guard { cwd: PathBuf, before: Snapshot }

/// Chỉ chụp khi chạy ở quyền `verify`.
pub async fn begin(mode: &str, cwd: &Path) -> Option<Guard> {
    if mode != "verify" { return None; }
    Some(Guard { before: snapshot(cwd).await?, cwd: cwd.to_path_buf() })
}

impl Guard {
    /// Tệp mới, bị sửa hoặc bị hoàn nguyên trong lúc chạy.
    pub async fn finish(self) -> Vec<String> {
        let Some(after) = snapshot(&self.cwd).await else { return Vec::new() };
        let mut out: Vec<String> = after.iter().filter(|(p, v)| self.before.get(*p) != Some(v)).map(|(p, _)| p.clone()).collect();
        out.extend(self.before.keys().filter(|p| !after.contains_key(*p)).cloned());
        out.sort();
        out
    }
}

/// Gắn cảnh báo vào lời đáp của worker.
pub fn warn(text: &mut String, files: &[String]) {
    if files.is_empty() { return; }
    let shown: Vec<&str> = files.iter().take(20).map(String::as_str).collect();
    text.push_str(&format!(
        "\n\n⚠️ Quyền `verify` nhưng có {} tệp bị thay đổi trong lúc chạy (có thể do worker khác chạy song song): {}",
        files.len(), shown.join(", ")
    ));
}

pub fn mark(out: &mut Value, files: Vec<String>) {
    if files.is_empty() { return; }
    out["verify_dirty"] = json!(true);
    out["verify_dirty_files"] = json!(files);
}
