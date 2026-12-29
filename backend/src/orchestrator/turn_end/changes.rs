//! Git của một lượt chạy: HEAD đầu lượt, tệp mã đã đổi và commit mới.
use std::collections::BTreeSet;
use std::path::Path;
use std::time::SystemTime;
use tokio::process::Command;

pub struct Snapshot {
    pub(super) head: Option<String>,
    pub(super) started: SystemTime,
}

pub(super) async fn git(cwd: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").arg("-C").arg(cwd).args(args).output().await.ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub async fn snapshot(cwd: &Path) -> Snapshot {
    Snapshot { head: git(cwd, &["rev-parse", "HEAD"]).await, started: SystemTime::now() }
}

fn is_code_file(path: &str) -> bool {
    let mut parts = path.split('/').rev();
    let name = parts.next().unwrap_or("");
    !(name == "CHANGELOG.md" || name == "package-lock.json" || name.ends_with(".lock"))
        && !parts.any(|dir| dir == ".ai" || dir == "docs")
}

/// Tệp mã đổi trong lượt: đã commit từ đầu lượt, cộng tệp chưa commit được sửa trong lượt
/// (lọc theo giờ sửa để không tính phần dở dang có từ trước).
pub async fn code_files(cwd: &Path, snap: &Snapshot) -> Vec<String> {
    let Some(before) = snap.head.as_deref() else { return Vec::new() };
    let lines = |out: Option<String>| out.unwrap_or_default().lines().map(str::to_string).collect::<Vec<_>>();
    let range = format!("{before}..HEAD");
    let diff = ["-c", "core.quotepath=false", "diff", "--name-only", "--relative"];
    let mut files: BTreeSet<String> = lines(git(cwd, &[&diff[..], &[range.as_str()]].concat()).await).into_iter().collect();
    let mut dirty = lines(git(cwd, &[&diff[..], &["HEAD"]].concat()).await);
    dirty.extend(lines(git(cwd, &["-c", "core.quotepath=false", "ls-files", "--others", "--exclude-standard"]).await));
    files.extend(dirty.into_iter().filter(|f| {
        std::fs::metadata(cwd.join(f)).and_then(|m| m.modified()).is_ok_and(|t| t >= snap.started)
    }));
    files.into_iter().filter(|f| is_code_file(f)).collect()
}

/// Commit mới trong lượt (`mã tiêu đề`), cũ trước mới sau.
pub async fn new_commits(cwd: &Path, snap: &Snapshot) -> Vec<String> {
    let Some(before) = snap.head.as_deref() else { return Vec::new() };
    let range = format!("{before}..HEAD");
    let out = git(cwd, &["log", "-10", "--format=%h %s", &range]).await.unwrap_or_default();
    out.lines().rev().map(str::to_string).collect()
}
