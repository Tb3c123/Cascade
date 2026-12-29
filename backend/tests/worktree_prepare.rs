//! Tạo worktree nền: xóa giữa chừng, khởi động lại, chặn lượt chạy, tin chờ và tạo song song.

mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::db::{cli_session_repo, run_repo, thread_repo::ThreadRow};
use cascade_server::state::AppState;
use cascade_server::worktree::{git, prepare, state};
use common::{new_test_app, send, setup_active_session, TestApp};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

struct Rig { app: TestApp, repo: PathBuf, cookie: String, csrf: String }

async fn rig() -> Rig {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let repo = app.config.workspace_root.join("Cascade");
    for args in [&["init", "-q", "-b", "main"][..], &["add", "."],
        &["-c", "user.name=t", "-c", "user.email=t@localhost", "commit", "-qm", "init"]] {
        git::run(&repo, args).unwrap();
    }
    Rig { app, repo, cookie, csrf }
}

impl Rig {
    async fn call(&self, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
        let b = Request::builder().method(method).uri(uri).header(header::COOKIE, &self.cookie)
            .header("x-csrf-token", &self.csrf).header(header::CONTENT_TYPE, "application/json");
        let req = b.body(body.map_or_else(Body::empty, |v| Body::from(v.to_string()))).unwrap();
        let (st, _, out) = send(&self.app.router, req).await;
        (st, out)
    }
    fn state(&self) -> AppState { AppState::new(self.app.config.clone(), self.app.db.clone()) }
    async fn create(&self) -> (String, Value) {
        let body = json!({ "title": "Nền", "workspace_id": "cascade", "worktree": true });
        let (st, thr) = self.call("POST", "/api/threads", Some(body)).await;
        assert_eq!(st, StatusCode::CREATED, "{thr}");
        (thr["id"].as_str().unwrap().to_string(), thr)
    }
    async fn status(&self, id: &str) -> Value { self.call("GET", &format!("/api/threads/{id}/worktree"), None).await.1 }
    async fn until(&self, id: &str, done: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..500 {
            let s = self.status(id).await;
            if done(&s) { return s; }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        panic!("quá hạn: {}", self.status(id).await);
    }
    async fn register(&self, id: &str) -> prepare::Job {
        let row = ThreadRow {
            id: id.into(), title: "Nền".into(), workspace_id: Some("cascade".into()),
            workspace_path: Some(self.repo.to_string_lossy().into_owned()), execution_mode: "auto".into(),
            agent_role: "free".into(), skills: vec![], preferred_cli: "auto".into(), preferred_tier: "balanced".into(),
            preferred_model: String::new(), preferred_effort: "medium".into(), parent_thread_id: None,
            checkpoint_summary: None, worktree_branch: None, created_at: 1, updated_at: 1, kanboard_task_id: None,
            kanboard_project_id: None, is_remote_run: false, kind: "personal".into(), archived_at: None, pinned_at: None,
        };
        prepare::register(&self.state(), row).await.unwrap().1
    }
}

fn has_branch(repo: &Path, branch: &str) -> bool { git::run(repo, &["rev-parse", "--verify", "-q", branch]).is_ok() }

#[tokio::test]
async fn deleted_while_preparing_job_removes_worktree() {
    let r = rig().await;
    let job = r.register("thr_a").await;
    let (st, out) = r.call("DELETE", "/api/threads/thr_a", None).await;
    assert_eq!(st, StatusCode::OK, "{out}");
    prepare::run_job(r.state(), job.clone()).await;
    assert!(!Path::new(&job.wt.path).exists() && !has_branch(&r.repo, &job.wt.branch));
    assert!(!git::run(&r.repo, &["worktree", "list"]).unwrap().contains("thr_a"));
}

#[tokio::test]
async fn restart_marks_failed_keeps_pending_and_retry_recovers() {
    let r = rig().await;
    let job = r.register("thr_b").await;
    let msg = json!({ "content": "xin chào", "cli": "nope" });
    assert_eq!(r.call("POST", "/api/threads/thr_b/messages", Some(msg)).await.0, StatusCode::ACCEPTED);
    assert_eq!(r.call("POST", "/api/threads/thr_b/worktree/retry", None).await.0, StatusCode::CONFLICT);
    assert_eq!(r.app.db.run(state::fail_interrupted).await.unwrap(), 1);
    let s = r.status("thr_b").await;
    assert_eq!((s["state"].as_str(), s["has_pending"].as_bool()), (Some("failed"), Some(true)), "{s}");
    assert!(s["error"].as_str().unwrap().contains("khởi động lại"));
    let (_, msgs) = r.call("GET", "/api/threads/thr_b/messages", None).await;
    assert_eq!(msgs["items"], json!([]), "không tự gửi");
    // Lần thử hỏng để lại worktree đã khóa và nhánh: retry phải dọn rồi tạo lại được.
    git::run(&r.repo, &["worktree", "add", "--lock", "-b", &job.wt.branch, &job.wt.path]).unwrap();
    let (st, s) = r.call("POST", "/api/threads/thr_b/worktree/retry", None).await;
    assert_eq!((st, s["state"].as_str(), s["attempt"].as_i64()), (StatusCode::OK, Some("preparing"), Some(2)), "{s}");
    r.until("thr_b", |s| s["state"] == "ready").await;
}

#[tokio::test]
async fn preparing_thread_blocks_turns_merge_and_project_delete() {
    let r = rig().await;
    let lock = state::repo_lock(&r.repo);
    let held = lock.lock().unwrap(); // giữ job đứng ở bước tạo nhánh
    let (id, thr) = r.create().await;
    assert_eq!(thr["worktree_state"], "preparing");
    assert!(thr["workspace_path"].as_str().unwrap().ends_with(&id), "không trỏ vào kho chính: {thr}");
    let tid = id.clone();
    let (err, active) = r.app.db.run(move |c| {
        let err = run_repo::begin_turn(c, &tid, "run_x", "ủy quyền", "claude", 1).err().map(|e| e.to_string());
        Ok((err, cli_session_repo::has_active_run(c, &tid)?))
    }).await.unwrap();
    assert!(err.unwrap().contains("đang được chuẩn bị") && !active);
    for path in ["merge", "rollover"] {
        let (st, out) = r.call("POST", &format!("/api/threads/{id}/{path}"), Some(json!({}))).await;
        assert_eq!(st, StatusCode::CONFLICT, "{path}: {out}");
    }
    assert_eq!(r.call("DELETE", "/api/workspaces/cascade", None).await.0, StatusCode::CONFLICT);
    let (_, list) = r.call("GET", "/api/threads", None).await;
    assert_eq!(list["items"][0]["worktree_state"], "preparing", "{list}");
    drop(held);
    r.until(&id, |s| s["state"] == "ready" && s["step"] == "ready").await;
}

#[tokio::test]
async fn failed_auto_send_keeps_pending() {
    let r = rig().await;
    let lock = state::repo_lock(&r.repo);
    let held = lock.lock().unwrap();
    let (id, _) = r.create().await;
    let uri = format!("/api/threads/{id}/messages");
    let msg = json!({ "content": "làm đi", "cli": "nope" });
    let (st, out) = r.call("POST", &uri, Some(msg.clone())).await;
    assert_eq!((st, &out), (StatusCode::ACCEPTED, &json!({ "queued": true, "worktree_state": "preparing" })));
    assert_eq!(r.call("POST", &uri, Some(msg)).await.0, StatusCode::CONFLICT);
    drop(held);
    let s = r.until(&id, |s| s["state"] == "ready" && s["error"] != "").await;
    assert_eq!(s["has_pending"], true, "{s}");
}

#[tokio::test]
async fn two_worktrees_on_one_repo_both_ready() {
    let r = rig().await;
    let (a, b) = (r.register("thr_e1aaaa").await, r.register("thr_e2bbbb").await);
    tokio::join!(prepare::run_job(r.state(), a.clone()), prepare::run_job(r.state(), b.clone()));
    for job in [a, b] {
        assert_eq!(r.status(&job.wt.thread_id).await["state"], "ready");
        assert!(Path::new(&job.wt.path).join("AGENTS.md").is_file() && has_branch(&r.repo, &job.wt.branch));
    }
}
