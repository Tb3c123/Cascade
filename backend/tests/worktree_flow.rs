//! Worktree cho từng chat: tạo, nối tệp dùng chung, diff cả nhánh, gộp (ff, merge, xung đột) và gỡ.

use cascade_server::api::integrations::overview::diff::collect;
use cascade_server::worktree::{git, ops};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn sh(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@localhost"]).args(args)
        .output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn setup(tag: &str) -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("cascade_wt_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let repo = base.join("repo");
    fs::create_dir_all(repo.join(".ai")).unwrap();
    fs::create_dir_all(repo.join("frontend/node_modules/x")).unwrap();
    fs::write(repo.join(".gitignore"), ".ai/\nfrontend/node_modules/\n/AGENTS.local.md\n").unwrap();
    fs::write(repo.join("AGENTS.local.md"), "luật riêng\n").unwrap();
    fs::write(repo.join("a.txt"), "một\n").unwrap();
    sh(&repo, &["init", "-q", "-b", "main"]);
    sh(&repo, &["config", "user.name", "t"]);
    sh(&repo, &["config", "user.email", "t@localhost"]);
    sh(&repo, &["add", "."]);
    sh(&repo, &["commit", "-qm", "init"]);
    // Tệp mới chưa commit, không bị bỏ qua: không được nối sang worktree.
    fs::write(repo.join(".worktreeinclude"), "# thử\nghi-chu.txt\n../ngoai\n").unwrap();
    fs::write(repo.join("ghi-chu.txt"), "x\n").unwrap();
    (repo, base.join("worktrees"))
}

fn commit(dir: &Path, file: &str, text: &str) {
    fs::write(dir.join(file), text).unwrap();
    sh(dir, &["add", file]);
    sh(dir, &["commit", "-qm", file]);
}

#[test]
fn branch_names_are_ascii_slugs() {
    assert_eq!(git::branch_name("Sửa lỗi đăng nhập!", "thr_abcdef123456"), "cascade/sua-loi-dang-nhap-123456");
    assert_eq!(git::branch_name("   ", "thr_1"), "cascade/chat-thr_1");
}

#[test]
fn create_links_ignored_files_and_stays_clean() {
    let (repo, root) = setup("create");
    let made = ops::create(&repo, &root, "ws", "thr_1", "Thử nhánh", None, false).unwrap();
    assert_eq!((made.branch.as_str(), made.base_ref.as_str()), ("cascade/thu-nhanh-thr_1", "main"));
    let wt = &made.path;
    assert!(wt.join(".ai").is_symlink() && wt.join("frontend/node_modules").is_symlink());
    assert_eq!(fs::read_to_string(wt.join("AGENTS.local.md")).unwrap(), "luật riêng\n");
    assert!(!wt.join("ghi-chu.txt").exists(), "tệp mới chưa commit thuộc thư mục chính");
    assert_eq!(sh(wt, &["status", "--porcelain"]), "", "symlink không hiện thành tệp mới");
    assert_eq!(git::git_dir(wt).unwrap(), fs::canonicalize(repo.join(".git")).unwrap());
    assert_eq!(git::main_ai_dir(wt).map(PathBuf::from), Some(fs::canonicalize(repo.join(".ai")).unwrap()));
    assert!(git::main_ai_dir(&repo).is_none());
    assert!(ops::create(&repo, &root, "ws", "thr_1", "lại", None, false).is_err(), "không ghi đè worktree cũ");
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}

#[test]
fn drop_check_then_merge_fast_forward() {
    let (repo, root) = setup("ff");
    let m = ops::create(&repo, &root, "ws", "thr_2", "ff", None, false).unwrap();
    assert!(ops::safe_to_drop(&repo, &m.path, &m.branch, "main").is_ok(), "chưa làm gì thì xóa được");
    fs::write(m.path.join("a.txt"), "dở\n").unwrap();
    assert!(ops::safe_to_drop(&repo, &m.path, &m.branch, "main").unwrap_err().contains("chưa commit"));
    assert!(ops::merge(&repo, &m.path, &m.branch, "main").is_err(), "còn thay đổi thì không gộp");
    sh(&m.path, &["commit", "-qam", "sửa"]);
    assert!(ops::safe_to_drop(&repo, &m.path, &m.branch, "main").unwrap_err().contains("chưa gộp"));
    let base = ops::merge_base(&m.path, "main");
    let d = collect(&m.path, "branch", base.as_deref());
    assert_eq!(d.scope, "branch");
    assert!(d.diff.contains("+dở"));
    assert_eq!(ops::merge(&repo, &m.path, &m.branch, "main"), Ok("ff"));
    assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "dở\n");
    assert_eq!(ops::merge(&repo, &m.path, &m.branch, "main"), Ok("nothing"));
    assert!(ops::safe_to_drop(&repo, &m.path, &m.branch, "main").is_ok());
    ops::remove(&repo, &m.path, &m.branch, true).unwrap();
    assert!(!m.path.exists());
    assert_eq!(sh(&repo, &["branch", "--list", &m.branch]), "");
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}

#[test]
fn diverged_merges_and_conflict_aborts() {
    let (repo, root) = setup("conflict");
    let a = ops::create(&repo, &root, "ws", "thr_3", "a", None, false).unwrap();
    commit(&a.path, "b.txt", "b\n");
    commit(&repo, "c.txt", "c\n");
    assert_eq!(ops::merge(&repo, &a.path, &a.branch, "main"), Ok("merge"));
    let b = ops::create(&repo, &root, "ws", "thr_4", "b", None, false).unwrap();
    commit(&b.path, "a.txt", "nhánh\n");
    commit(&repo, "a.txt", "main\n");
    let err = ops::merge(&repo, &b.path, &b.branch, "main").unwrap_err();
    let ops::MergeError::Conflict { files, base_ref, pushed, message } = err else { panic!("{err}") };
    assert_eq!((files, base_ref.as_str(), pushed), (vec!["a.txt".to_string()], "main", false));
    assert!(message.contains("a.txt") && message.contains("rebase"), "{message}");
    assert_eq!(sh(&repo, &["status", "--porcelain", "--untracked-files=no"]), "", "đã hủy gộp");
    fs::write(repo.join("a.txt"), "dở\n").unwrap();
    assert!(ops::merge(&repo, &b.path, &b.branch, "main").unwrap_err().to_string().contains("Thư mục chính"));
    sh(&repo, &["checkout", "-q", "a.txt"]);
    // Nhánh đã có trên remote thì gợi ý merge thay vì rebase.
    sh(&repo, &["update-ref", "refs/remotes/origin/b", &b.branch]);
    let err = ops::merge(&repo, &b.path, &b.branch, "main").unwrap_err();
    assert!(matches!(&err, ops::MergeError::Conflict { pushed: true, .. }) && err.to_string().contains("git merge"), "{err}");
    // Rebase dở (xung đột) thì từ chối gọn, kể cả khi không biết thư mục worktree.
    assert!(git::run(&b.path, &["-c", "user.name=t", "-c", "user.email=t@localhost", "rebase", "main"]).is_err());
    for err in [ops::merge(&repo, &b.path, &b.branch, "main"), ops::merge_into(&repo, &b.branch, "main")] {
        let err = err.unwrap_err();
        assert!(matches!(err, ops::MergeError::Blocked(_)) && err.to_string().contains("rebase dở"), "{err}");
    }
    sh(&b.path, &["rebase", "--abort"]);
    ops::remove(&repo, &b.path, &b.branch, false).unwrap();
    assert_ne!(sh(&repo, &["branch", "--list", &b.branch]), "", "giữ nhánh khi không yêu cầu xóa");
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}

#[test]
fn not_a_repo_is_refused() {
    let dir = std::env::temp_dir().join(format!("cascade_wt_norepo_{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    assert!(ops::create(&dir, &dir.join("w"), "ws", "thr_5", "x", None, false).unwrap_err().contains("kho git"));
    let _ = fs::remove_dir_all(&dir);
}
