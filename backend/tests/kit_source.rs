//! Nguồn kiến thức trên repo git thật trong /tmp: remote bare, bản HomeNas và kit là liên kết.

use cascade_server::config::AppConfig;
use cascade_server::error::AppError;
use cascade_server::kit::{self, actions};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn write(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

fn config(root: &Path, shared: PathBuf) -> AppConfig {
    AppConfig {
        port: 0, db_path: root.join("c.db"), data_dir: root.join("data"), workspace_root: root.join("ws"),
        shared_dir: shared, claude_home: root.join(".claude"), codex_home: root.join(".codex"),
        agy_bin: "none".into(), claude_bin: "none".into(), codex_bin: "none".into(),
        cookie_secure: false, static_dir: None, master_key: [7u8; 32],
    }
}

fn conflict(r: Result<impl std::fmt::Debug, AppError>, needle: &str) {
    match r {
        Err(AppError::Conflict(m)) => assert!(m.contains(needle), "{m}"),
        other => panic!("cần Conflict chứa '{needle}', nhận {other:?}"),
    }
}

#[tokio::test]
async fn kit_follows_homenas_with_fast_forward_only() {
    for (k, v) in [("GIT_AUTHOR_NAME", "t"), ("GIT_AUTHOR_EMAIL", "t@example.invalid"), ("GIT_COMMITTER_NAME", "t"), ("GIT_COMMITTER_EMAIL", "t@example.invalid")] {
        std::env::set_var(k, v);
    }
    let root = PathBuf::from(format!("/tmp/cascade_kit_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let (remote, seed, home) = (root.join("remote.git"), root.join("seed"), root.join("ws/HomeNas"));
    fs::create_dir_all(&root).unwrap();
    git(&root, &["init", "-q", "--bare", "-b", "main", remote.to_str().unwrap()]);
    git(&root, &["clone", "-q", remote.to_str().unwrap(), seed.to_str().unwrap()]);
    write(&seed.join("shared/skills/a.md"), "v1");
    write(&seed.join("platform/b.txt"), "nas");
    git(&seed, &["add", "-A"]);
    git(&seed, &["commit", "-qm", "đầu"]);
    git(&seed, &["push", "-q", "origin", "HEAD:main"]);
    git(&root, &["clone", "-q", remote.to_str().unwrap(), home.to_str().unwrap()]);
    fs::create_dir_all(root.join("ws/cascade")).unwrap();
    std::os::unix::fs::symlink("../HomeNas/shared", root.join("ws/cascade/kit")).unwrap();
    let cfg = config(&root, root.join("ws/cascade/kit"));

    let s = kit::status(&cfg, true).await.unwrap();
    assert_eq!((s.kit_prefix.as_str(), s.branch.as_str(), s.ahead, s.behind), ("shared", "main", 0, 0));
    assert!(s.fetch_error.is_none() && s.local_changes.is_empty());

    // GitHub có thay đổi mới, trong và ngoài kit.
    write(&seed.join("shared/skills/a.md"), "v2");
    write(&seed.join("platform/b.txt"), "nas2");
    git(&seed, &["commit", "-qam", "mới"]);
    git(&seed, &["push", "-q", "origin", "HEAD:main"]);
    let s = kit::status(&cfg, true).await.unwrap();
    assert_eq!((s.behind, s.incoming_commits.len(), s.incoming_files.len()), (1, 1, 2));

    // Đang sửa đúng tệp sắp đổi: không pull, không mất phần sửa.
    write(&home.join("shared/skills/a.md"), "sửa tay");
    conflict(actions::update(&cfg).await, "shared/skills/a.md");
    assert_eq!(fs::read_to_string(home.join("shared/skills/a.md")).unwrap(), "sửa tay");
    git(&home, &["checkout", "--", "shared/skills/a.md"]);

    let up = actions::update(&cfg).await.unwrap();
    assert!(up.updated && up.files == 2 && up.from != up.to);
    assert_eq!(fs::read_to_string(home.join("shared/skills/a.md")).unwrap(), "v2");
    assert!(!actions::update(&cfg).await.unwrap().updated, "không có gì mới thì không làm gì");

    // Commit chỉ trong kit; tệp riêng tư bị chặn; tệp ngoài kit giữ nguyên.
    write(&home.join("shared/skills/new.md"), "kỹ năng mới");
    write(&home.join("platform/outside.txt"), "không thuộc kit");
    write(&home.join("shared/git/credentials"), "khoá");
    write(&home.join("shared/memory/HOST.md"), "tên máy, ổ đĩa");
    let bad = actions::commit(&cfg, "thêm kỹ năng", true).await;
    assert!(matches!(bad, Err(AppError::BadRequest(ref m)) if m.contains("shared/git/credentials") && m.contains("shared/memory/HOST.md")), "{bad:?}");
    fs::remove_dir_all(home.join("shared/git")).unwrap();
    fs::remove_dir_all(home.join("shared/memory")).unwrap();
    assert!(matches!(actions::commit(&cfg, "  ", true).await, Err(AppError::BadRequest(_))));
    let done = actions::commit(&cfg, "thêm kỹ năng", true).await.unwrap();
    assert!(done.pushed && done.files == 1, "{done:?}");
    git(&seed, &["pull", "-q", "--ff-only"]);
    assert!(seed.join("shared/skills/new.md").is_file() && !seed.join("platform/outside.txt").exists());
    assert!(git(&home, &["status", "--porcelain"]).contains("platform/outside.txt"));

    // GitHub đi trước: không commit đè; hai bên rẽ nhánh: không tự gộp.
    write(&seed.join("shared/skills/c.md"), "từ máy khác");
    git(&seed, &["add", "-A"]);
    git(&seed, &["commit", "-qm", "máy khác"]);
    git(&seed, &["push", "-q", "origin", "HEAD:main"]);
    write(&home.join("shared/skills/d.md"), "trên NAS");
    conflict(actions::commit(&cfg, "d", true).await, "Cập nhật trước");
    git(&home, &["add", "shared/skills/d.md"]);
    git(&home, &["commit", "-qm", "d"]);
    conflict(actions::update(&cfg).await, "rẽ nhánh");
    assert!(!home.join("shared/skills/c.md").exists());

    // Kit không thuộc repo nào.
    fs::create_dir_all(root.join("plain")).unwrap();
    let none = kit::status(&config(&root, root.join("plain")), false).await;
    assert!(matches!(none, Err(AppError::NotFound(_))));
    fs::remove_dir_all(&root).unwrap();
}
