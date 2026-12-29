//! Luồng HTTP của chat làm trên nhánh riêng: tạo, diff cả nhánh, chặn xóa khi chưa gộp, gộp rồi xóa.

mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use common::{new_test_app, send, setup_active_session};
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@localhost"]).args(args)
        .output().unwrap().status.success();
    assert!(ok, "git {args:?}");
}

fn req(method: &str, uri: &str, cookie: &str, csrf: &str, body: Option<Value>) -> Request<Body> {
    let b = Request::builder().method(method).uri(uri).header(header::COOKIE, cookie).header("x-csrf-token", csrf);
    match body {
        Some(v) => b.header(header::CONTENT_TYPE, "application/json").body(Body::from(v.to_string())).unwrap(),
        None => b.body(Body::empty()).unwrap(),
    }
}

/// REST tạo worktree nền: đợi tới khi `ready`.
async fn create_ready(app: &axum::Router, cookie: &str, csrf: &str, body: Value) -> (StatusCode, Value) {
    let (st, _, thr) = send(app, req("POST", "/api/threads", cookie, csrf, Some(body))).await;
    let uri = format!("/api/threads/{}/worktree", thr["id"].as_str().unwrap());
    for _ in 0..500 {
        if send(app, req("GET", &uri, cookie, csrf, None)).await.2["state"] == "ready" {
            return (st, thr);
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("worktree chưa sẵn sàng: {thr}");
}

#[tokio::test]
async fn worktree_chat_create_diff_merge_delete() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let repo = app.config.workspace_root.join("Cascade");
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["config", "user.name", "t"]);
    git(&repo, &["config", "user.email", "t@localhost"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "init"]);

    let free = json!({ "title": "Tự do", "worktree": true });
    assert_eq!(send(&app.router, req("POST", "/api/threads", &cookie, &csrf, Some(free))).await.0, StatusCode::BAD_REQUEST);

    let body = json!({ "title": "Sửa giao diện", "workspace_id": "cascade", "worktree": true });
    let (st, thr) = create_ready(&app.router, &cookie, &csrf, body).await;
    assert_eq!(st, StatusCode::CREATED, "{thr}");
    let tid = thr["id"].as_str().unwrap().to_string();
    let wt = std::path::PathBuf::from(thr["workspace_path"].as_str().unwrap());
    assert!(wt.starts_with(app.config.data_dir.join("worktrees/cascade")) && wt.join("AGENTS.md").is_file());
    let branch = thr["worktree_branch"].as_str().unwrap().to_string();
    assert!(branch.starts_with("cascade/sua-giao-dien-"), "{branch}");
    let (_, _, detail) = send(&app.router, req("GET", &format!("/api/threads/{tid}"), &cookie, &csrf, None)).await;
    assert_eq!(detail["thread"]["worktree_branch"], json!(branch));

    std::fs::write(wt.join("moi.txt"), "mới\n").unwrap();
    git(&wt, &["add", "."]);
    git(&wt, &["commit", "-qm", "moi"]);
    let uri = format!("/api/git/diff?workspace_id=cascade&thread_id={tid}&scope=branch");
    let (_, _, diff) = send(&app.router, req("GET", &uri, &cookie, &csrf, None)).await;
    assert_eq!((diff["scope"].as_str(), diff["has_branch"].as_bool()), (Some("branch"), Some(true)));
    assert!(diff["diff"].as_str().unwrap().contains("+mới"));

    let (dst, _, derr) = send(&app.router, req("DELETE", &format!("/api/threads/{tid}"), &cookie, &csrf, None)).await;
    assert_eq!(dst, StatusCode::CONFLICT, "nhánh chưa gộp thì chưa xóa: {derr}");
    let (mst, _, merged) = send(&app.router, req("POST", &format!("/api/threads/{tid}/merge"), &cookie, &csrf, None)).await;
    assert_eq!((mst, merged["result"].as_str()), (StatusCode::OK, Some("ff")), "{merged}");
    assert!(repo.join("moi.txt").is_file(), "đã vào nhánh main của thư mục chính");

    let (st, _, del) = send(&app.router, req("DELETE", &format!("/api/threads/{tid}"), &cookie, &csrf, None)).await;
    assert_eq!((st, del["worktree_removed"].as_bool()), (StatusCode::OK, Some(true)), "{del}");
    assert!(!wt.exists());
}

#[tokio::test]
async fn discard_branch_deletes_unmerged_work() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let repo = app.config.workspace_root.join("Cascade");
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "init"]);
    let body = json!({ "title": "Bỏ", "workspace_id": "cascade", "worktree": true });
    let (_, thr) = create_ready(&app.router, &cookie, &csrf, body).await;
    let tid = thr["id"].as_str().unwrap();
    let wt = std::path::PathBuf::from(thr["workspace_path"].as_str().unwrap());
    std::fs::write(wt.join("dở.txt"), "x").unwrap();
    let uri = format!("/api/threads/{tid}?discard_branch=true");
    assert_eq!(send(&app.router, req("DELETE", &uri, &cookie, &csrf, None)).await.0, StatusCode::OK);
    assert!(!wt.exists());
}

#[tokio::test]
async fn merge_conflict_returns_files_and_moving_workspace_keeps_worktree_path() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let repo = app.config.workspace_root.join("Cascade");
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["config", "user.name", "t"]);
    git(&repo, &["config", "user.email", "t@localhost"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "init"]);
    let body = json!({ "title": "Đụng", "workspace_id": "cascade", "worktree": true });
    let (_, thr) = create_ready(&app.router, &cookie, &csrf, body).await;
    let tid = thr["id"].as_str().unwrap().to_string();
    let wt = std::path::PathBuf::from(thr["workspace_path"].as_str().unwrap());
    for (dir, text) in [(&wt, "nhánh"), (&repo, "main")] {
        std::fs::write(dir.join("AGENTS.md"), text).unwrap();
        git(dir, &["commit", "-qam", text]);
    }
    let (st, _, err) = send(&app.router, req("POST", &format!("/api/threads/{tid}/merge"), &cookie, &csrf, None)).await;
    assert_eq!((st, err["code"].as_str(), &err["files"]), (StatusCode::CONFLICT, Some("merge_conflict"), &json!(["AGENTS.md"])), "{err}");
    assert_eq!((err["base_ref"].as_str(), err["pushed"].as_bool()), (Some("main"), Some(false)));
    assert!(err["error"].as_str().unwrap().contains("Xung đột") && err["message"] == err["error"]);

    let moved = app.root.join("moved");
    std::fs::create_dir_all(&moved).unwrap();
    let body = json!({ "path": moved.to_string_lossy() });
    let (st, _, out) = send(&app.router, req("PATCH", "/api/workspaces/cascade", &cookie, &csrf, Some(body))).await;
    assert_eq!(st, StatusCode::OK, "{out}");
    let (_, _, detail) = send(&app.router, req("GET", &format!("/api/threads/{tid}"), &cookie, &csrf, None)).await;
    assert_eq!(detail["thread"]["workspace_path"], thr["workspace_path"], "không ghi đè đường dẫn worktree");
}
