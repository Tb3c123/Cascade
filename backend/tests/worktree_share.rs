//! `.worktreeinclude` có mẫu `*`/`**`: khớp, chỉ nối thứ git bỏ qua, chặn thoát ra ngoài kho, giới hạn trần.

use cascade_server::worktree::{ops, pattern, share};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@localhost"]).args(args)
        .output().unwrap().status.success();
    assert!(ok, "git {args:?}");
}

fn put(root: &Path, rel: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "x\n").unwrap();
}

fn setup(tag: &str, include: &str, files: &[&str]) -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("cascade_share_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let repo = base.join("repo");
    put(&repo, "cfg/keep.txt");
    fs::write(repo.join(".gitignore"), "*.local\nbuild/\nout-*\n/link*\n.worktreeinclude\n").unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "init"]);
    files.iter().for_each(|f| put(&repo, f));
    fs::write(repo.join(".worktreeinclude"), include).unwrap();
    (repo, base.join("worktrees"))
}

#[test]
fn glob_semantics() {
    let hit = pattern::matches;
    assert!(hit("*.local", "a.local") && hit("*.local", "x/y/a.local") && !hit("*.local", "a.local/b"));
    assert!(hit("cfg/*.local", "cfg/a.local") && !hit("cfg/*.local", "x/cfg/a.local") && !hit("cfg/*.local", "cfg/d/a.local"));
    assert!(hit("cfg/**/*.local", "cfg/a.local") && hit("cfg/**/*.local", "cfg/d/e/a.local") && hit("build/**", "build"));
    let parsed = pattern::parse("# c\nplain\n../x*\n/abs*\na/\u{7}*\nout-*/\n");
    assert_eq!((parsed.literals, parsed.globs), (vec!["plain".to_string()], vec!["out-*".to_string()]));
    let many: String = (0..80).map(|i| format!("p{i}*\n")).collect();
    assert_eq!(pattern::parse(&many).globs.len(), 50);
}

#[test]
fn links_only_ignored_matches_and_skips_children() {
    let files = ["a.local", "cfg/b.local", "cfg/d/c.local", "build/deep/z.bin", "new.txt"];
    let (repo, root) = setup("glob", "*.local\nbuild*\nbuild/**/*.bin\n*.txt\n../*\n", &files);
    let made = ops::create(&repo, &root, "ws", "thr_g", "g", None, false).unwrap();
    for rel in ["a.local", "cfg/b.local", "cfg/d", "build"] {
        assert!(made.path.join(rel).exists(), "{rel}");
    }
    assert!(made.path.join("a.local").is_symlink() && made.path.join("build").is_symlink());
    assert!(!made.path.join("build/deep").is_symlink(), "cha đã nối thì không nối con");
    assert!(!made.path.join("new.txt").exists(), "tệp không bị bỏ qua thì không nối");
    assert!(share::link_shared(&repo, &made.path).is_empty(), "chạy lại không nối đè");
    let exclude = fs::read_to_string(repo.join(".git/info/exclude")).unwrap();
    assert_eq!(exclude.lines().filter(|l| *l == "/a.local").count(), 1);
    let status = Command::new("git").arg("-C").arg(&made.path).args(["status", "--porcelain"]).output().unwrap();
    assert!(status.stdout.is_empty(), "{}", String::from_utf8_lossy(&status.stdout));
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}

#[test]
fn refuses_sources_outside_repo_and_loops() {
    let (repo, root) = setup("escape", "link*\nlinked-literal\n", &[]);
    let outside = repo.parent().unwrap().join("outside");
    put(&outside, "secret");
    std::os::unix::fs::symlink(&outside, repo.join("link-out")).unwrap();
    std::os::unix::fs::symlink(repo.parent().unwrap(), repo.join("link-loop")).unwrap();
    let made = ops::create(&repo, &root, "ws", "thr_e", "e", None, false).unwrap();
    assert!(!made.path.join("link-out").exists() && !made.path.join("link-loop").exists());
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}

#[test]
fn glob_links_are_capped() {
    let names: Vec<String> = (0..230).map(|i| format!("out-{i:03}")).collect();
    let files: Vec<&str> = names.iter().map(String::as_str).collect();
    let (repo, root) = setup("cap", "out-*\n", &files);
    let made = ops::create(&repo, &root, "ws", "thr_c", "c", None, false).unwrap();
    let linked = names.iter().filter(|n| made.path.join(n).is_symlink()).count();
    assert_eq!(linked, 200);
    assert!(made.path.join("out-000").is_symlink() && !made.path.join("out-229").exists(), "thứ tự ổn định");
    let _ = fs::remove_dir_all(repo.parent().unwrap());
}
