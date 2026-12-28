//! Kit tự cập nhật trên repo git thật trong /tmp: chỉ fast-forward khi an toàn và rảnh.

use cascade_server::config::AppConfig;
use cascade_server::db::Db;
use cascade_server::kit::{auto, state};
use cascade_server::state::AppState;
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

fn app(root: &Path, shared: PathBuf) -> AppState {
    let cfg = AppConfig {
        port: 0, db_path: root.join("c.db"), data_dir: root.join("data"), workspace_root: root.join("ws"),
        shared_dir: shared, claude_home: root.join(".claude"), codex_home: root.join(".codex"),
        agy_bin: "none".into(), claude_bin: "none".into(), codex_bin: "none".into(),
        cookie_secure: false, static_dir: None, master_key: [7u8; 32],
    };
    let db = Db::open(&cfg.db_path).unwrap();
    AppState::new(cfg, db)
}

fn publish(seed: &Path, file: &str, body: &str) {
    write(&seed.join(file), body);
    git(seed, &["add", "-A"]);
    git(seed, &["commit", "-qm", "bí mật trong tiêu đề"]);
    git(seed, &["push", "-q", "origin", "HEAD:main"]);
}

#[tokio::test]
async fn kit_updates_only_when_safe() {
    for (k, v) in [("GIT_AUTHOR_NAME", "t"), ("GIT_AUTHOR_EMAIL", "t@example.invalid"), ("GIT_COMMITTER_NAME", "t"), ("GIT_COMMITTER_EMAIL", "t@example.invalid")] {
        std::env::set_var(k, v);
    }
    let root = PathBuf::from(format!("/tmp/cascade_kit_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let (remote, seed, home) = (root.join("remote.git"), root.join("seed"), root.join("ws/HomeNas"));
    fs::create_dir_all(&root).unwrap();
    git(&root, &["init", "-q", "--bare", "-b", "main", remote.to_str().unwrap()]);
    git(&root, &["clone", "-q", remote.to_str().unwrap(), seed.to_str().unwrap()]);
    publish(&seed, "shared/skills/a.md", "v1");
    git(&root, &["clone", "-q", remote.to_str().unwrap(), home.to_str().unwrap()]);
    let st = app(&root, home.join("shared"));
    let read = |p: &str| fs::read_to_string(home.join(p)).unwrap();

    let r = auto::check_now(&st).await;
    assert_eq!((r.status.state.as_str(), r.updated), ("ok", false));
    assert!(r.status.checked_at.is_some());

    // Kit nằm trong repo dùng chung, chưa đánh dấu: chỉ báo có bản mới.
    publish(&seed, "shared/skills/a.md", "v2");
    let r = auto::check_now(&st).await;
    assert!(!r.updated && r.status.message.as_deref().unwrap().contains("Có bản mới"), "{r:?}");
    assert_eq!(read("shared/skills/a.md"), "v1");
    write(&home.join("shared/.cascade-kit"), "");

    // Đang có lượt chạy thì chờ.
    let run = st.runs.create("run_1", "t1");
    let r = auto::check_now(&st).await;
    assert_eq!((r.status.state.as_str(), r.updated), ("waiting_idle", false));
    run.mark_finished();

    // Sửa đúng tệp sắp đổi: giữ nguyên, cảnh báo được lưu lại.
    write(&home.join("shared/skills/a.md"), "sửa tay");
    let r = auto::check_now(&st).await;
    assert_eq!((r.status.state.as_str(), r.status.conflict_files), ("local_edits", 1));
    assert_eq!((state::load(&st.config).state.as_str(), read("shared/skills/a.md").as_str()), ("local_edits", "sửa tay"));
    git(&home, &["checkout", "--", "shared/skills/a.md"]);

    // Sửa tệp khác không cản việc kéo.
    write(&home.join("shared/skills/mine.md"), "của tôi");
    let r = auto::check_now(&st).await;
    assert_eq!((r.status.state.as_str(), r.updated, r.files), ("ok", true, 1));
    assert!(r.status.updated_at.is_some() && r.status.sync_error.is_none() && r.status.conflict_files == 0);
    assert_eq!((read("shared/skills/a.md").as_str(), read("shared/skills/mine.md").as_str()), ("v2", "của tôi"));

    // API không lộ nhánh, SHA, remote hay tiêu đề commit.
    let json = serde_json::to_string(&r).unwrap();
    let head = git(&home, &["rev-parse", "--short", "HEAD"]);
    for leak in [head.as_str(), "remote.git", "main", "bí mật"] {
        assert!(!json.contains(leak), "lộ {leak}: {json}");
    }

    // Hai bên rẽ nhánh: không tự gộp.
    publish(&seed, "shared/skills/c.md", "từ máy khác");
    git(&home, &["add", "shared/skills/mine.md"]);
    git(&home, &["commit", "-qm", "trên máy"]);
    let r = auto::check_now(&st).await;
    assert_eq!(r.status.state, "diverged");
    assert!(!home.join("shared/skills/c.md").exists());

    // Mất nguồn: báo offline, không kèm địa chỉ.
    fs::rename(&remote, root.join("gone.git")).unwrap();
    let r = auto::check_now(&st).await;
    assert_eq!(r.status.state, "offline");
    assert!(!serde_json::to_string(&r).unwrap().contains("remote.git"));

    // Kit không thuộc repo nào.
    fs::create_dir_all(root.join("plain")).unwrap();
    let r = auto::check_now(&app(&root, root.join("plain"))).await;
    assert_eq!(r.status.state, "local_only");
    fs::remove_dir_all(&root).unwrap();
}
