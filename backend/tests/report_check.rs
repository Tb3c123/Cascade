//! Nhắc báo cáo: có commit mới mà không có `.ai/*.html` mới thì gắn thẻ; có HTML mới hoặc không commit thì thôi.

use cascade_server::orchestrator::turn_end::{missing_report, snapshot, tag_if_missing, tag_if_solo};
use std::fs;
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@localhost"]).args(args)
        .output().unwrap().status.success();
    assert!(ok, "git {args:?}");
}

fn commit(dir: &Path, name: &str) {
    fs::write(dir.join(name), name).unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-qm", name]);
}

#[tokio::test]
async fn tags_commits_without_new_html() {
    let dir = std::env::temp_dir().join(format!("cascade_report_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(".ai/artifacts")).unwrap();
    git(&dir, &["init", "-q"]);
    commit(&dir, "a.txt");

    let snap = snapshot(&dir).await;
    assert_eq!(missing_report(&dir, &snap).await, None, "chưa commit gì");
    commit(&dir, "b.txt");
    commit(&dir, "c.txt");
    assert_eq!(missing_report(&dir, &snap).await, Some(2));
    let mut text = "Xong.".to_string();
    tag_if_missing(&dir, &snap, &mut text).await;
    assert_eq!(text, "Xong.\n[CASCADE_NO_REPORT]{\"commits\":2}[/CASCADE_NO_REPORT]");

    fs::write(dir.join(".ai/artifacts/REPORT-x.html"), "<h1>x</h1>").unwrap();
    assert_eq!(missing_report(&dir, &snap).await, None, "đã có báo cáo trong thư mục con");

    let plain = std::env::temp_dir().join(format!("cascade_report_nogit_{}", std::process::id()));
    fs::create_dir_all(&plain).unwrap();
    assert_eq!(missing_report(&plain, &snapshot(&plain).await).await, None, "không phải repo git");
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&plain);
}

#[tokio::test]
async fn tags_large_solo_turns() {
    let dir = std::env::temp_dir().join(format!("cascade_solo_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("docs")).unwrap();
    git(&dir, &["init", "-q"]);
    commit(&dir, "base.rs");
    let snap = snapshot(&dir).await;
    for name in ["a.rs", "b.rs", "c.rs"] { commit(&dir, name); }
    for name in ["d.rs", "e.rs", "CHANGELOG.md", "Cargo.lock", "docs/x.md"] { fs::write(dir.join(name), name).unwrap(); }
    let mut text = "Xong.".to_string();
    tag_if_solo(&dir, &snap, &mut text).await;
    assert_eq!(text, "Xong.", "5 tệp mã thì chưa gắn");
    fs::write(dir.join("base.rs"), "sửa").unwrap();
    tag_if_solo(&dir, &snap, &mut text).await;
    assert_eq!(text, "Xong.\n[CASCADE_SOLO]{\"files\":6}[/CASCADE_SOLO]");
    let _ = fs::remove_dir_all(&dir);
}
