//! Diff cho tab Review: chưa commit (kể cả tệp mới), từ đầu lượt, commit gần nhất, cắt ở ranh giới tệp.

use cascade_server::api::integrations::overview::diff::{collect, MAX_BYTES};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@localhost"]).args(args)
        .output().unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn repo(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cascade_diff_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q"]);
    fs::write(dir.join("a.txt"), "một\nhai\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "a"]);
    dir
}

#[test]
fn uncommitted_includes_untracked_files() {
    let dir = repo("unc");
    fs::write(dir.join("a.txt"), "một\nhai sửa\n").unwrap();
    fs::write(dir.join("mới.txt"), "x\n").unwrap();
    let out = collect(&dir, "uncommitted", None);
    assert_eq!(out.scope, "uncommitted");
    assert!(out.diff.contains("+hai sửa") && out.diff.contains("-hai"), "{}", out.diff);
    assert!(out.diff.contains("b/mới.txt"), "tên tiếng Việt không bị mã hóa: {}", out.diff);
    assert!(!out.truncated && out.skipped.is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn turn_scope_spans_commits_made_in_the_turn() {
    let dir = repo("turn");
    let base = git(&dir, &["rev-parse", "HEAD"]);
    fs::write(dir.join("b.txt"), "b\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "b"]);
    fs::write(dir.join("a.txt"), "đổi\n").unwrap();
    let out = collect(&dir, "turn", Some(&base));
    assert_eq!((out.scope, out.base.as_deref()), ("turn", Some(base.as_str())));
    assert!(out.diff.contains("b/b.txt") && out.diff.contains("+đổi"));
    let plain = collect(&dir, "uncommitted", Some(&base));
    assert!(!plain.diff.contains("b/b.txt"), "chưa commit thì không gồm commit b");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn bad_turn_base_falls_back_to_uncommitted() {
    let dir = repo("bad");
    for bad in ["--output=/tmp/x", "deadbeef00", ""] {
        let out = collect(&dir, "turn", Some(bad));
        assert_eq!((out.scope, out.base), ("uncommitted", None), "base {bad:?}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn last_scope_and_first_commit() {
    let dir = repo("last");
    assert_eq!(collect(&dir, "last", None).diff, "", "chỉ có một commit");
    fs::write(dir.join("a.txt"), "ba\n").unwrap();
    git(&dir, &["commit", "-qam", "c"]);
    let out = collect(&dir, "last", None);
    assert_eq!(out.scope, "last");
    assert!(out.diff.contains("+ba"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn large_diff_is_cut_at_file_boundary() {
    let dir = repo("big");
    for i in 0..6 {
        fs::write(dir.join(format!("f{i}.txt")), "dòng dài\n".repeat(9_000)).unwrap();
    }
    git(&dir, &["add", "."]);
    let out = collect(&dir, "uncommitted", None);
    assert!(out.truncated && out.diff.len() <= MAX_BYTES);
    assert!(out.diff.starts_with("diff --git ") && out.diff.ends_with('\n'));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn many_untracked_files_are_counted_not_listed() {
    let dir = repo("many");
    fs::create_dir_all(dir.join("rác")).unwrap();
    for i in 0..60 {
        fs::write(dir.join(format!("rác/{i}.txt")), "x\n").unwrap();
    }
    let out = collect(&dir, "uncommitted", None);
    assert_eq!((out.skipped.len(), out.skipped_count), (20, 20), "40 tệp đầu hiện, 20 tệp sau chỉ đếm");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn not_a_repo_returns_empty() {
    let dir = std::env::temp_dir().join(format!("cascade_diff_norepo_{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    assert_eq!(collect(&dir, "turn", None).diff, "");
    let _ = fs::remove_dir_all(&dir);
}
