//! 0.41.0: vá nền A4–A6, bảng `team_issue_threads`, `done_at` và rollover.
#[allow(dead_code)]
mod common;

use axum::body::Body;
use axum::http::{header, Request};
use cascade_server::api::thread_create::{create_row, CreateThreadReq};
use cascade_server::db::rooms::{self, issue_threads as it, work, Room};
use cascade_server::orchestrator::rollover::execute_rollover;
use cascade_server::state::AppState;
use common::{new_test_app, send, setup_active_session, TestApp};
use serde_json::json;
use std::{fs, path::Path, process::Command};

fn sh(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@localhost"]).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Dự án có `origin/main`; thư mục chính đang ở nhánh cá nhân đi trước một commit.
fn repo(app: &TestApp) {
    let dir = app.config.workspace_root.join("HomeNas");
    let bare = app.root.join("origin.git");
    sh(&app.root, &["init", "-q", "--bare", "origin.git"]);
    fs::write(dir.join(".gitignore"), ".env\nbi-mat.txt\n").unwrap();
    for args in [&["init", "-q", "-b", "main"][..], &["add", "."], &["commit", "-qm", "init"]] { sh(&dir, args); }
    sh(&dir, &["remote", "add", "origin", bare.to_str().unwrap()]);
    for args in [&["push", "-q", "origin", "main"][..], &["checkout", "-qb", "rieng"]] { sh(&dir, args); }
    for (f, text) in [("ca-nhan.txt", "x"), (".env", "K=1"), ("bi-mat.txt", "y"), (".worktreeinclude", "bi-mat.txt\n")] {
        fs::write(dir.join(f), text).unwrap();
    }
    sh(&dir, &["add", "ca-nhan.txt"]);
    sh(&dir, &["commit", "-qm", "riêng"]);
}

#[tokio::test]
async fn teams_worktree_is_isolated_and_follows_rollover() {
    let app = new_test_app();
    repo(&app);
    let st = AppState::new(app.config.clone(), app.db.clone());
    let make = |remote| CreateThreadReq {
        title: "[A-1] x".into(), workspace_id: Some("homenas".into()), worktree: Some(true),
        is_remote_run: remote, base_branch: Some("main".into()), ..Default::default()
    };
    let remote = create_row(&st, make(true)).await.unwrap();
    let wt = Path::new(remote.workspace_path.as_deref().unwrap()).to_path_buf();
    assert!(!wt.join(".env").exists() && !wt.join("bi-mat.txt").exists(), "lượt remote không nhận tệp riêng");
    assert!(!wt.join("ca-nhan.txt").exists(), "không mang commit nhánh cá nhân");
    let local = create_row(&st, make(false)).await.unwrap();
    assert!(Path::new(local.workspace_path.as_deref().unwrap()).join(".env").exists());
    // Chưa commit gì: xóa được dù `origin/main` không nằm trong nhánh cá nhân.
    let dir = app.config.workspace_root.join("HomeNas");
    let branch = remote.worktree_branch.clone().unwrap();
    cascade_server::worktree::ops::safe_to_drop(&dir, &wt, &branch, "rieng").unwrap();

    let key = it::IssueThreadKey { room_id: "r".into(), issue_id: "i".into(), ..Default::default() };
    let (k, tid) = (key.clone(), remote.id.clone());
    app.db.run(move |c| { it::bind_current(c, &tid, &k, 1)?; it::set_done_at(c, "", "r", "i", Some(5)) }).await.unwrap();
    let child = execute_rollover(&st, &remote, None, true, true).await.unwrap().new_thread.unwrap();
    let cur = app.db.run(move |c| it::find_current(c, &key)).await.unwrap().unwrap();
    assert_eq!((cur.thread_id, cur.done_at), (child.id, Some(5)));
}

#[tokio::test]
async fn hosts_do_not_collide_done_at_tracks_status_and_delete_unlinks() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let auth = |b: axum::http::request::Builder| b.header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie).header("x-csrf-token", &csrf);
    let body = Body::from(json!({ "name": "AlphaApp" }).to_string());
    send(&app.router, auth(Request::post("/api/workspaces")).body(body).unwrap()).await;
    let st = AppState::new(app.config.clone(), app.db.clone());
    let mut ids = Vec::new();
    for _ in 0..3 {
        ids.push(create_row(&st, CreateThreadReq { title: "t".into(), ..Default::default() }).await.unwrap().id);
    }
    app.db.run(move |c| {
        let key = |host: &str| it::IssueThreadKey { host_url: host.into(), room_id: "r".into(), issue_id: "i".into(), ..Default::default() };
        it::bind_current(c, &ids[0], &key("http://a/"), 1)?;
        it::bind_current(c, &ids[1], &key("http://b"), 1)?;
        assert_eq!(it::find_current(c, &key("http://a"))?.unwrap().thread_id, ids[0]);
        it::bind_current(c, &ids[2], &key("http://a"), 2)?;
        let all = it::list_by_issue(c, "http://a", "r", "i")?;
        assert_eq!(all.iter().map(|r| r.is_current).collect::<Vec<_>>(), [true, false]);
        it::mark_room_done(c, "http://a", "r", 7)?;
        it::set_done_at(c, "http://a", "r", "i", Some(9))?;
        assert_eq!(it::find_current(c, &key("http://a"))?.unwrap().done_at, Some(7), "không đẩy lùi mốc");
        assert_eq!(it::find_current(c, &key("http://b"))?.unwrap().done_at, None);

        let room = Room { id: "r".into(), name: "Web".into(), workspace_id: Some("alphaapp".into()), ..blank_room() };
        rooms::insert_room(c, &room)?;
        let mut issue = work::Issue::new("i".into(), "r".into(), 1);
        issue.title = "x".into();
        work::insert(c, &mut issue)?;
        it::bind_current(c, &ids[0], &key(""), 3)?;
        for (status, done) in [("done", true), ("todo", false), ("done", true)] {
            issue.status = status.into();
            work::update(c, &issue)?;
            assert_eq!(it::find_current(c, &key(""))?.unwrap().done_at.is_some(), done, "{status}");
        }
        c.execute_batch("INSERT INTO team_local_projects VALUES ('','r','p','alphaapp');
            INSERT INTO team_local_agents (agent_id, room_ref, workspace_id) VALUES ('ag1', 'r', 'alphaapp');
            INSERT INTO team_joined_rooms (id,host_url,room_id,room_name,member_id,peer_token,display_name,device_label,local_workspace_id,joined_at)
            VALUES ('j','http://a','r','n','m','t','d','l','alphaapp',1);").unwrap();
        assert_eq!(it::list_open_rooms(c)?, [("http://a".to_string(), "r".to_string())]);
        Ok(())
    }).await.unwrap();

    let req = auth(Request::delete("/api/workspaces/alphaapp")).body(Body::empty()).unwrap();
    assert!(send(&app.router, req).await.0.is_success());
    let left: i64 = app.db.run(|c| Ok(c.query_row(
        "SELECT (SELECT COUNT(*) FROM team_local_projects) + (SELECT COUNT(local_workspace_id) FROM team_joined_rooms)
              + (SELECT COUNT(workspace_id) FROM team_rooms) + (SELECT COUNT(*) FROM team_local_agents WHERE workspace_id != '')",
        [], |r| r.get(0)).unwrap())).await.unwrap();
    assert_eq!(left, 0);
}

fn blank_room() -> Room {
    Room {
        id: String::new(), name: String::new(), workspace_id: None, host_name: "h".into(), invite_code: Some("c".into()),
        invite_expires_at: 0, created_at: 0, git_repo_url: String::new(), git_base_branch: "main".into(), git_push_mode: "branch".into(),
    }
}
