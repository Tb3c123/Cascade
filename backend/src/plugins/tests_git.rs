//! Clone thật từ repo git cục bộ (giao thức `file` chỉ mở trong test), cài và cập nhật.

use super::{install, repo_url, staging, store};
use crate::config::AppConfig;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

fn config(tag: &str) -> (PathBuf, AppConfig) {
    let root = std::env::temp_dir().join(format!("cascade_plugin_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("data")).unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    let cfg = AppConfig {
        port: 0, db_path: root.join("data/cascade.db"), data_dir: root.join("data"), workspace_root: root.join("ws"),
        shared_dir: root.join("shared"), claude_home: root.join("claude"), codex_home: root.join("codex"),
        agy_bin: "none".into(), claude_bin: "none".into(), codex_bin: "none".into(), cookie_secure: false,
        master_key: [7; 32], static_dir: None,
    };
    (root, cfg)
}

fn git(dir: &Path, args: &[&str]) {
    let ok = std::process::Command::new("git").arg("-C").arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "protocol.file.allow=always"]).args(args)
        .output().unwrap().status.success();
    assert!(ok, "git {args:?}");
}

fn commit(dir: &Path, path: &str, body: &str) {
    fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
    fs::write(dir.join(path), body).unwrap();
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-qm", "x"]);
}

async fn preview(cfg: &AppConfig, src: &Path) -> Result<(String, staging::Staging, super::Manifest), crate::error::AppError> {
    let repo = repo_url::parse("https://github.com/o/demo").unwrap();
    staging::create(cfg, &repo, &format!("file://{}", src.display()), "file").await
}

#[cfg(unix)]
#[tokio::test]
async fn clone_skips_symlinks_then_installs_and_updates_by_sha() {
    let (root, cfg) = config("update");
    let src = root.join("src");
    git(&src, &["init", "-q"]);
    std::os::unix::fs::symlink("/etc/hostname", src.join("leak")).unwrap();
    commit(&src, "skills/one/SKILL.md", "---\nname: one-skill\ndescription: d\n---\nv1\n");
    let (sid, meta, m) = preview(&cfg, &src).await.unwrap();
    assert_eq!((meta.symlinks.len(), m.symlinks_skipped, meta.sha.len()), (1, 1, 40));
    let tree = cfg.data_dir.join("plugins/.staging").join(&sid);
    assert!(fs::symlink_metadata(tree.join("tree/leak")).is_err() && !tree.join("repo").exists());
    install::install(&cfg, &sid, None, &HashMap::new()).unwrap();
    assert!(staging::open(&cfg, &sid).is_err());
    let first = meta.sha.clone();

    commit(&src, "skills/two/SKILL.md", "---\nname: two\ndescription: d\n---\n");
    let (sid, meta2, m2) = preview(&cfg, &src).await.unwrap();
    let old = store::load(&cfg).plugins["o-demo"].clone();
    let d = install::diff(&old.manifest, &m2);
    assert_eq!((d.skills_added, d.skills_changed.len()), (vec!["two".to_string()], 0));
    // Cập nhật lỗi (skills.json hỏng) giữ nguyên bản cũ.
    fs::write(cfg.data_dir.join("skills.json"), "{hong").unwrap();
    assert!(install::update(&cfg, "o-demo", &sid).is_err());
    assert_eq!(store::load(&cfg).plugins["o-demo"].sha, first);
    fs::remove_file(cfg.data_dir.join("skills.json")).unwrap();

    let (sid, ..) = preview(&cfg, &src).await.unwrap();
    install::update(&cfg, "o-demo", &sid).unwrap();
    assert_eq!(store::load(&cfg).plugins["o-demo"].sha, meta2.sha);
    assert!(store::version_dir(&cfg, "o-demo", &first).is_dir());
    store::cleanup(&cfg);
    assert!(!store::version_dir(&cfg, "o-demo", &first).exists());
    assert!(store::version_dir(&cfg, "o-demo", &meta2.sha).is_dir());
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn clone_rejects_submodules_and_forbidden_protocol() {
    let (root, cfg) = config("sub");
    let src = root.join("src");
    git(&src, &["init", "-q"]);
    commit(&src, "SKILL.md", "x");
    let repo = repo_url::parse("https://github.com/o/demo").unwrap();
    let url = format!("file://{}", src.display());
    assert!(staging::create(&cfg, &repo, &url, "https").await.is_err(), "file:// bị chặn khi chỉ cho https");
    git(&src, &["update-index", "--add", "--cacheinfo", &format!("160000,{},vendor", "1".repeat(40))]);
    git(&src, &["commit", "-qm", "sub"]);
    assert!(preview(&cfg, &src).await.unwrap_err().to_string().contains("submodule"));
    assert_eq!(fs::read_dir(cfg.data_dir.join("plugins/.staging")).unwrap().count(), 0);
    let _ = fs::remove_dir_all(root);
}
