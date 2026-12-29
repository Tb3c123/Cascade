//! Tạo, gộp và gỡ worktree. Mọi hàm chạy đồng bộ (gọi qua `spawn_blocking`) và trả lỗi tiếng Việt.
use super::git::{branch_name, run};
use super::share;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Created {
    pub path: PathBuf,
    pub branch: String,
    pub base_ref: String,
}

/// `start_point`: điểm tách khác nhánh đang checkout (`base_ref` vẫn là đích để gộp).
/// `remote`: lượt của máy khác, tuyệt đối không nối tệp riêng của máy này vào worktree.
pub fn create(repo: &Path, root: &Path, ws: &str, thread_id: &str, title: &str, start_point: Option<&str>, remote: bool) -> Result<Created, String> {
    if !repo.join(".git").is_dir() {
        return Err("Dự án chưa là kho git nên không tạo được nhánh riêng.".into());
    }
    let base_ref = run(repo, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    if base_ref == "HEAD" {
        return Err("Thư mục dự án đang ở trạng thái detached HEAD, hãy checkout một nhánh trước.".into());
    }
    let path = root.join(ws).join(thread_id);
    if path.exists() {
        return Err(format!("Thư mục worktree đã tồn tại: {}", path.display()));
    }
    fs::create_dir_all(path.parent().unwrap_or(root)).map_err(|e| format!("không tạo được thư mục worktree: {e}"))?;
    let branch = branch_name(title, thread_id);
    let p = path.to_string_lossy().into_owned();
    run(repo, &["worktree", "add", "--no-track", "-b", &branch, &p, start_point.unwrap_or(&base_ref)])
        .map_err(|e| format!("git worktree add lỗi: {e}"))?;
    // Khóa để `git worktree prune` chạy từ nơi không thấy thư mục dữ liệu không xóa mất worktree.
    let _ = run(repo, &["worktree", "lock", "--reason", "Cascade chat", &p]);
    if !remote {
        share::link_shared(repo, &path);
    }
    Ok(Created { path, branch, base_ref })
}

fn dirty(dir: &Path, untracked: bool) -> bool {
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

/// Gộp nhánh vào nhánh gốc trong thư mục chính: fast-forward nếu được, không thì tạo merge commit.
/// Xung đột thì hủy gộp, trả danh sách tệp xung đột để nhờ agent rebase.
pub fn merge(repo: &Path, path: &Path, branch: &str, base_ref: &str) -> Result<&'static str, String> {
    if dirty(path, true) {
        return Err("Nhánh còn thay đổi chưa commit. Nhờ agent commit trước khi gộp.".into());
    }
    merge_into(repo, branch, base_ref)
}

/// Phần gộp khi nhánh không còn worktree nào (không có thay đổi dở để kiểm tra).
pub fn merge_into(repo: &Path, branch: &str, base_ref: &str) -> Result<&'static str, String> {
    let current = run(repo, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    if current != base_ref {
        return Err(format!("Thư mục chính đang ở nhánh {current}, không phải {base_ref}."));
    }
    if dirty(repo, false) {
        return Err(format!("Thư mục chính có thay đổi chưa commit trên {base_ref}, hãy commit hoặc cất đi trước."));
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
    let files = run(repo, &["diff", "--name-only", "--diff-filter=U"]).unwrap_or_default().replace('\n', ", ");
    let _ = run(repo, &["merge", "--abort"]);
    if files.is_empty() {
        return Err(format!("Gộp không thành: {why}"));
    }
    Err(format!("Xung đột ở: {files}. Đã hủy gộp; hãy nhờ agent rebase nhánh lên {base_ref} rồi gộp lại."))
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
