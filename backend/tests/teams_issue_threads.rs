//! 0.41.0 (C3+C4): 1 Issue = 1 chat, chặn chat bận trước khi giữ việc, hạn dọn theo `done_at`.
#[allow(dead_code)]
mod common;

use axum::{body::Body, http::{header, Request, StatusCode}, routing::get, Json, Router};
use cascade_server::api::thread_create::CreateThreadReq;
use cascade_server::db::{rooms::issue_threads as it, Db};
use cascade_server::rooms::issue_thread::{resolve_or_create, Scope};
use cascade_server::session::forward::{self, Turn};
use cascade_server::state::AppState;
use cascade_server::storage::lifecycle_worker::run_round;
use common::{new_test_app, send, setup_active_session, TestApp};
use serde_json::{json, Value};
use std::{fs, process::Command, time::{Duration, SystemTime}};

type Auth = (String, String, Vec<u8>);

async fn call(app: &TestApp, auth: &Auth, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    let req = Request::builder().method(method).uri(uri).header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &auth.0).header("x-csrf-token", &auth.1).body(Body::from(body.to_string())).unwrap();
    let (status, _, out) = send(&app.router, req).await;
    (status, out)
}

async fn sql(db: &Db, text: String) {
    db.run(move |c| { c.execute_batch(&text).unwrap(); Ok(()) }).await.unwrap();
}

fn joined(id: &str, host: &str) -> String {
    format!("INSERT INTO team_joined_rooms (id,host_url,room_id,room_name,member_id,peer_token,display_name,device_label,joined_at)
             VALUES ('{id}','{host}','r','n','m','t','d','l',1);")
}

fn scope(host: &str, agent: &str) -> Scope {
    Scope { host_url: host.into(), room_id: "r".into(), issue_id: "i".into(), agent_id: agent.into() }
}

fn want(mode: &str, remote: bool, ws: Option<&str>) -> CreateThreadReq {
    CreateThreadReq {
        title: "[A-1] x".into(), workspace_id: ws.map(Into::into), execution_mode: Some(mode.into()),
        worktree: Some(ws.is_some()), is_remote_run: remote, kind: "team_issue".into(), ..Default::default()
    }
}

#[tokio::test]
async fn same_key_reuses_one_thread_with_fresh_rights_and_busy_blocks_claim() {
    let app = new_test_app();
    let auth = setup_active_session(&app.router).await;
    let st = AppState::new(app.config.clone(), app.db.clone());
    let first = resolve_or_create(&st, &scope("http://127.0.0.1:1/", ""), want("turbo", true, None)).await.unwrap();
    let again = resolve_or_create(&st, &scope("http://127.0.0.1:1", ""), want("plan", true, None)).await.unwrap();
    assert_eq!((again.id.as_str(), again.execution_mode.as_str()), (first.id.as_str(), "plan"));
    let id = first.id.clone();
    let saved = app.db.run(move |c| cascade_server::db::thread_repo::get_thread(c, &id)).await.unwrap().unwrap();
    assert_eq!(saved.execution_mode, "plan", "không giữ quyền turbo cũ");
    for (s, remote) in [(scope("http://b", ""), true), (scope("http://127.0.0.1:1", ""), false), (scope("http://127.0.0.1:1", "ag"), true)] {
        assert_ne!(resolve_or_create(&st, &s, want("plan", remote, None)).await.unwrap().id, first.id, "{s:?} {remote}");
    }

    // Chat đang chạy: trả 409 trước khi gọi Host (địa chỉ Host ở đây không kết nối được).
    sql(&app.db, joined("j", "http://127.0.0.1:1") + &format!(
        "INSERT INTO messages (id,thread_id,seq,run_id,role,content,status,created_at)
         VALUES ('m','{}',1,'x','assistant','','streaming',0);", first.id)).await;
    let body = json!({ "joined_room_id": "j", "issue_id": "i" });
    let (status, out) = call(&app, &auth, "POST", "/api/rooms/peer/self-claim", body).await;
    assert_eq!(status, StatusCode::CONFLICT, "{out}");
    assert!(out.to_string().contains("đang bận"), "{out}");

    let uri = "/api/rooms/local/issue-threads?host_url=http://127.0.0.1:1&room_id=r&issue_id=i";
    let (_, list) = call(&app, &auth, "GET", uri, json!({})).await;
    let items = list["items"].as_array().unwrap();
    assert_eq!(items.len(), 3, "{list}");
    assert!(items.iter().any(|i| i["thread_id"] == first.id.as_str() && i["busy"] == true));
}

#[tokio::test]
async fn missing_worktree_gets_a_new_thread() {
    let app = new_test_app();
    let dir = app.config.workspace_root.join("HomeNas");
    for args in [&["init", "-q", "-b", "main"][..], &["add", "."], &["commit", "-qm", "init"]] {
        let ok = Command::new("git").arg("-C").arg(&dir).args(["-c", "user.name=t", "-c", "user.email=t@localhost"]).args(args).status().unwrap();
        assert!(ok.success());
    }
    let st = AppState::new(app.config.clone(), app.db.clone());
    let key = scope("", "");
    let run = || resolve_or_create(&st, &key, want("plan", false, Some("homenas")));
    let first = run().await.unwrap();
    assert_eq!(run().await.unwrap().id, first.id);
    fs::remove_dir_all(first.workspace_path.as_deref().unwrap()).unwrap();
    let next = run().await.unwrap();
    assert_ne!(next.id, first.id);
    assert_ne!(next.worktree_branch, first.worktree_branch);
}

#[tokio::test]
async fn cleanup_follows_done_at_and_sync_uses_local_time() {
    let app = new_test_app();
    let auth = setup_active_session(&app.router).await;
    let st = AppState::new(app.config.clone(), app.db.clone());
    let native = "11111111-1111-1111-1111-111111111111";
    let file = app.config.claude_home.join(format!("projects/-p/{native}.jsonl"));
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, format!("{}\n", json!({ "cwd": "/x/a", "customTitle": "việc" }))).unwrap();
    let old = SystemTime::now() - Duration::from_secs(3600);
    fs::File::options().write(true).open(&file).unwrap().set_modified(old).unwrap();

    std::env::set_var("CASCADE_ALLOW_HTTP_PEER", "1");
    let status = std::sync::Arc::new(std::sync::Mutex::new("done"));
    let seen = status.clone();
    let host = Router::new().route("/api/rooms/r/issues", get(move || async move {
        Json(json!({ "issues": [{ "id": "i", "status": *seen.lock().unwrap(), "done_at": 0 }] }))
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, host).await });

    let thread = resolve_or_create(&st, &scope(&url, ""), want("plan", true, None)).await.unwrap();
    sql(&app.db, joined("j", &url)).await;
    let turn = Turn { thread_id: thread.id.clone(), cli: "claude".into(), seq: 0, fresh: true, rotated: None };
    forward::bind(&app.db, &turn, native.into()).await;
    sql(&app.db, "UPDATE native_session_lifecycle SET last_used_at = 1000".into()).await;
    let due = || async { !run_round(&st, true).await.unwrap().is_empty() };
    let done_at = |v: &str| sql(&app.db, format!("UPDATE team_issue_threads SET done_at = {v}"));
    assert!(!due().await, "Issue chưa Done");
    done_at("1000").await;
    assert!(due().await);
    sql(&app.db, "UPDATE native_session_lifecycle SET last_used_at = strftime('%s','now') - 86400".into()).await;
    assert!(!due().await, "vừa chat sau Done");
    sql(&app.db, "UPDATE native_session_lifecycle SET last_used_at = 1000".into()).await;
    done_at("NULL").await;
    assert!(!due().await, "mở lại thì hủy dọn");

    if Command::new("python3").arg("-V").output().is_ok() {
        cascade_server::rooms::peer_runtime::issue_sync::sync_once(&st).await.unwrap();
        assert!(!due().await, "Host gửi done_at = 0 không làm dọn sớm");
        *status.lock().unwrap() = "todo";
        cascade_server::rooms::peer_runtime::issue_sync::sync_once(&st).await.unwrap();
        let left: i64 = app.db.run(|c| Ok(c.query_row("SELECT COUNT(done_at) FROM team_issue_threads", [], |r| r.get(0)).unwrap())).await.unwrap();
        assert_eq!(left, 0, "mở lại trên Host");
    }

    assert!(call(&app, &auth, "DELETE", "/api/rooms/joined/j", json!({})).await.0.is_success());
    let key = it::IssueThreadKey { host_url: url, room_id: "r".into(), issue_id: "i".into(), is_remote_run: true, ..Default::default() };
    let row = app.db.run(move |c| it::find_current(c, &key)).await.unwrap().unwrap();
    assert!(row.done_at.is_some_and(|t| t > 1000), "rời phòng đánh dấu done_at");

    // Phiên Issue cũ không có mapping: không tự dọn.
    sql(&app.db, "DELETE FROM team_issue_threads".into()).await;
    assert!(!due().await);
}
