//! Tạo và gỡ worktree (phần gộp ở `merge`). Mọi hàm chạy đồng bộ (gọi qua `spawn_blocking`) và trả lỗi tiếng Việt.
use super::git::{branch_name, run};
pub use super::merge::{merge, merge_into, MergeError};
use super::{share, state};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Created {
    pub path: PathBuf,
    pub branch: String,
    pub base_ref: String,
}

/// Đường dẫn, nhánh và điểm tách dự kiến của một worktree chưa tạo.
#[derive(Clone, Debug)]
pub struct Plan {
    pub path: PathBuf,
    pub branch: String,
    pub base_ref: String,
    pub base_sha: String,
}

/// Kiểm tra nhanh (không ghi gì vào kho).
pub fn plan(repo: &Path, root: &Path, ws: &str, thread_id: &str, title: &str) -> Result<Plan, String> {
    if !repo.join(".git").is_dir() {
        return Err("Dự án chưa là kho git nên không tạo được nhánh riêng.".into());
    }
    let base_ref = run(repo, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    if base_ref == "HEAD" {
        return Err("Thư mục dự án đang ở trạng thái detached HEAD, hãy checkout một nhánh trước.".into());
    }
    let base_sha = run(repo, &["rev-parse", "HEAD"])?;
    let path = root.join(ws).join(thread_id);
    if path.exists() {
        return Err(format!("Thư mục worktree đã tồn tại: {}", path.display()));
    }
    Ok(Plan { path, branch: branch_name(title, thread_id), base_ref, base_sha })
}

/// Tạo worktree rồi nối tệp chung, giữ khóa kho suốt hai bước; `on_share` chạy giữa hai bước.
pub fn add(repo: &Path, plan: &Plan, start: &str, remote: bool, on_share: impl FnOnce()) -> Result<(), String> {
    let lock = state::repo_lock(repo);
    let _held = lock.lock().unwrap_or_else(|e| e.into_inner());
    fs::create_dir_all(plan.path.parent().unwrap_or(&plan.path)).map_err(|e| format!("không tạo được thư mục worktree: {e}"))?;
    let p = plan.path.to_string_lossy().into_owned();
    run(repo, &["worktree", "add", "--no-track", "-b", &plan.branch, &p, start])
        .map_err(|e| format!("git worktree add lỗi: {e}"))?;
    // Khóa để `git worktree prune` chạy từ nơi không thấy thư mục dữ liệu không xóa mất worktree.
    let _ = run(repo, &["worktree", "lock", "--reason", "Cascade chat", &p]);
    on_share();
    if !remote {
        share::link_shared(repo, &plan.path);
    }
    Ok(())
}

/// `start_point`: điểm tách khác nhánh đang checkout (`base_ref` vẫn là đích để gộp).
/// `remote`: lượt của máy khác, tuyệt đối không nối tệp riêng của máy này vào worktree.
pub fn create(repo: &Path, root: &Path, ws: &str, thread_id: &str, title: &str, start_point: Option<&str>, remote: bool) -> Result<Created, String> {
    let p = plan(repo, root, ws, thread_id, title)?;
    add(repo, &p, start_point.unwrap_or(&p.base_ref), remote, || {})?;
    Ok(Created { path: p.path, branch: p.branch, base_ref: p.base_ref })
}

pub(super) fn dirty(dir: &Path, untracked: bool) -> bool {
    let flag = if untracked { "--untracked-files=normal" } else { "--untracked-files=no" };
    run(dir, &["status", "--porcelain", flag]).map(|s| !s.is_empty()).unwrap_or(true)
}

/// `Err(lý do)` nếu xóa worktree sẽ mất việc: còn thay đổi chưa commit hoặc nhánh chưa gộp.
pub fn safe_to_drop(repo: &Path, path: &Path, branch: &str, base_ref: &str) -> Result<(), String> {
    if path.is_dir() && dirty(path, true) {
        return Err(format!("Nhánh {branch} còn thay đổi chưa commit."));
    }
    if run(repo, &["rev-parse", "--verify", "-q", branch]).is_ok()
        && run(repo, &["merge-base", "--is-ancestor", branch, base_ref]).is_err()
        // Nhánh tách từ `origin/…` mà chưa có commit riêng: mọi commit vẫn còn trên ref từ xa.
        && run(repo, &["for-each-ref", "--count=1", "--contains", branch, "refs/remotes"]).map_or(true, |s| s.is_empty())
    {
        return Err(format!("Nhánh {branch} có commit chưa gộp vào {base_ref}."));
    }
    Ok(())
}

/// Gỡ worktree; `drop_branch` thì xóa luôn nhánh (kể cả chưa gộp: bên gọi đã hỏi người dùng).
pub fn remove(repo: &Path, path: &Path, branch: &str, drop_branch: bool) -> Result<(), String> {
    use crate::storage::protect::check_worktree;
    check_worktree(path, Some(branch)).and_then(|()| check_worktree(repo, None)).map_err(|e| e.to_string())?;
    let lock = state::repo_lock(repo);
    let _held = lock.lock().unwrap_or_else(|e| e.into_inner());
    let p = path.to_string_lossy().into_owned();
    let _ = run(repo, &["worktree", "unlock", &p]);
    if run(repo, &["worktree", "remove", "--force", &p]).is_err() && path.exists() {
        fs::remove_dir_all(path).map_err(|e| format!("không xóa được thư mục worktree: {e}"))?;
        let _ = run(repo, &["worktree", "prune"]);
    }
    if drop_branch {
        let _ = run(repo, &["branch", "-D", branch]);
    }
    Ok(())
}

/// Commit chung gần nhất của nhánh với nhánh gốc, làm mốc cho diff "Cả nhánh".
pub fn merge_base(path: &Path, base_ref: &str) -> Option<String> {
    run(path, &["merge-base", base_ref, "HEAD"]).ok().filter(|s| !s.is_empty())
}

/// Thư mục worktree đang checkout `branch`, nếu có.
pub fn worktree_of(repo: &Path, branch: &str) -> Option<PathBuf> {
    let list = run(repo, &["worktree", "list", "--porcelain"]).ok()?;
    let want = format!("branch refs/heads/{branch}");
    list.split("\n\n").find(|block| block.lines().any(|l| l == want))?
        .lines().find_map(|l| l.strip_prefix("worktree ")).map(PathBuf::from)
}

/// Nhánh đang checkout của `repo`, sau khi chắc rằng `branch` là một nhánh cục bộ thật.
pub fn target_of(repo: &Path, branch: &str) -> Result<String, String> {
    let full = format!("refs/heads/{branch}");
    if branch.starts_with('-') || run(repo, &["rev-parse", "--verify", "-q", &full]).is_err() {
        return Err(format!("Không có nhánh {branch} trong dự án."));
    }
    let current = run(repo, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    if current == "HEAD" {
        return Err("Thư mục đích đang ở trạng thái detached HEAD.".into());
    }
    Ok(current)
}
