//! Gộp nhánh của chat vào nhánh gốc; xung đột thì hủy gộp và trả danh sách tệp để nhờ agent xử lý.
use super::git::run;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub enum MergeError {
    /// Đã hủy gộp thành công. `pushed`: nhánh đã có trên remote, không nên rebase.
    Conflict { files: Vec<String>, base_ref: String, pushed: bool, message: String },
    Blocked(String),
}

impl fmt::Display for MergeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Conflict { message, .. } | Self::Blocked(message) => f.write_str(message),
        }
    }
}

fn blocked<T>(why: impl Into<String>) -> Result<T, MergeError> { Err(MergeError::Blocked(why.into())) }

/// Nhánh đang được rebase dở trong `dir` (nội dung `head-name`), nếu có.
fn rebasing(dir: &Path) -> Option<String> {
    let git_dir = PathBuf::from(run(dir, &["rev-parse", "--git-dir"]).ok()?);
    let git_dir = if git_dir.is_absolute() { git_dir } else { dir.join(git_dir) };
    ["rebase-merge", "rebase-apply"].iter().map(|d| git_dir.join(d)).find(|d| d.is_dir())
        .map(|d| fs::read_to_string(d.join("head-name")).unwrap_or_default().trim().to_string())
}

/// Khi rebase dở, worktree ở detached HEAD nên phải dò mọi worktree theo `head-name`.
fn rebasing_branch(repo: &Path, branch: &str) -> bool {
    let want = format!("refs/heads/{branch}");
    let list = run(repo, &["worktree", "list", "--porcelain"]).unwrap_or_default();
    list.lines().filter_map(|l| l.strip_prefix("worktree ")).any(|p| rebasing(Path::new(p)).is_some_and(|h| h == want))
}

const REBASING: &str = "Nhánh đang rebase dở. Nhờ agent hoàn tất (git rebase --continue) hoặc hủy (git rebase --abort) rồi gộp lại.";

pub fn merge(repo: &Path, path: &Path, branch: &str, base_ref: &str) -> Result<&'static str, MergeError> {
    if rebasing(path).is_some() {
        return blocked(REBASING);
    }
    if super::ops::dirty(path, true) {
        return blocked("Nhánh còn thay đổi chưa commit. Nhờ agent commit trước khi gộp.");
    }
    merge_into(repo, branch, base_ref)
}

fn merging(repo: &Path) -> bool { run(repo, &["rev-parse", "--verify", "-q", "MERGE_HEAD"]).is_ok() }

/// Phần gộp khi nhánh không còn worktree nào (không có thay đổi dở để kiểm tra).
pub fn merge_into(repo: &Path, branch: &str, base_ref: &str) -> Result<&'static str, MergeError> {
    let lock = super::state::repo_lock(repo);
    let _held = lock.lock().unwrap_or_else(|e| e.into_inner());
    if rebasing_branch(repo, branch) {
        return blocked(REBASING);
    }
    let current = run(repo, &["rev-parse", "--abbrev-ref", "HEAD"]).map_err(MergeError::Blocked)?;
    if current != base_ref {
        return blocked(format!("Thư mục chính đang ở nhánh {current}, không phải {base_ref}."));
    }
    // Không đụng vào lần gộp dở của người dùng: `merge --abort` phía dưới sẽ hủy mất nó.
    if merging(repo) {
        return blocked("Thư mục chính đang có một lần gộp dở, hãy hoàn tất hoặc hủy trước.");
    }
    if super::ops::dirty(repo, false) {
        return blocked(format!("Thư mục chính có thay đổi chưa commit trên {base_ref}, hãy commit hoặc cất đi trước."));
    }
    let range = format!("{base_ref}..{branch}");
    if run(repo, &["rev-list", "--count", &range]).is_ok_and(|n| n == "0") {
        return Ok("nothing");
    }
    if run(repo, &["merge", "--ff-only", "-q", branch]).is_ok() {
        return Ok("ff");
    }
    let msg = format!("Gộp {branch} vào {base_ref}");
    let Err(why) = run(repo, &["merge", "--no-ff", "--no-edit", "-q", "-m", &msg, branch]) else { return Ok("merge") };
    Err(failed(repo, branch, base_ref, &why))
}

fn failed(repo: &Path, branch: &str, base_ref: &str, why: &str) -> MergeError {
    let files: Vec<String> = run(repo, &["diff", "--name-only", "--diff-filter=U", "-z"]).unwrap_or_default()
        .split('\0').filter(|f| !f.is_empty()).map(String::from).collect();
    if merging(repo) {
        let aborted = run(repo, &["merge", "--abort"]);
        if aborted.is_err() || merging(repo) {
            let detail = aborted.err().unwrap_or_default();
            return MergeError::Blocked(format!(
                "Gộp không thành và KHÔNG hủy được (git merge --abort: {detail}). Thư mục chính đang ở trạng thái gộp dở, hãy xử lý tay. Tệp xung đột: {}.",
                files.join(", ")));
        }
    }
    if files.is_empty() {
        return MergeError::Blocked(format!("Gộp không thành: {why}"));
    }
    let pushed = run(repo, &["for-each-ref", "--count=1", "--contains", branch, "refs/remotes"]).is_ok_and(|s| !s.is_empty());
    let advice = if pushed {
        format!("nhánh đã đẩy lên remote nên hãy nhờ agent gộp {base_ref} vào nhánh (git merge) rồi gộp lại")
    } else {
        format!("hãy nhờ agent rebase nhánh lên {base_ref} rồi gộp lại")
    };
    let message = format!("Xung đột ở: {}. Đã hủy gộp; {advice}.", files.join(", "));
    MergeError::Conflict { files, base_ref: base_ref.to_string(), pushed, message }
}
