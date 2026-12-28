//! 0.29.0 phía Host: lượt có chữ của máy khác bị hạn chế, `content_hash` v2, ping đã trả lời, bỏ `/tasks`, giữ riêng kênh.
#[allow(dead_code)]
mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::api::build_router;
use cascade_server::db::rooms::work::peer::content_hash_v2;
use cascade_server::state::AppState;
use common::{new_test_app, send, setup_active_session, TestApp};
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;

type Auth = Vec<(&'static str, String)>;

async fn call(app: &Router, method: &str, url: &str, auth: &Auth, body: Value) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(url).header(header::CONTENT_TYPE, "application/json");
    for (k, v) in auth { b = b.header(*k, v); }
    let (st, _, out) = send(app, b.body(Body::from(body.to_string())).unwrap()).await;
    (st, out)
}

struct Room { r: Router, base: String, id: String, host: Auth, peer: Auth, me: String }

async fn room(app: &TestApp) -> Room {
    let bin = app.root.join("claude-bin");
    std::fs::write(&bin, "#!/bin/sh\n[ \"$1\" = auth ] && exit 0\necho '{\"type\":\"result\"}'\n").unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut cfg = app.config.clone();
    cfg.claude_bin = bin.to_string_lossy().into_owned();
    let r = build_router(AppState::new(cfg, app.db.clone()));
    let (cookie, csrf, _) = setup_active_session(&r).await;
    let host: Auth = vec![("cookie", cookie), ("x-csrf-token", csrf)];
    let (_, snap) = call(&r, "POST", "/api/rooms", &host, json!({ "name": "Wedding" })).await;
    let id = snap["room"]["id"].as_str().unwrap().to_string();
    let base = format!("/api/rooms/{id}");
    let who = json!({ "invite_code": snap["room"]["invite_code"], "display_name": "Minh", "device_label": "Mac" });
    let (_, joined) = call(&r, "POST", &format!("{base}/join"), &vec![], who).await;
    let peer: Auth = vec![("authorization", format!("Bearer {}", joined["peer_token"].as_str().unwrap()))];
    let me = snap["members"][0]["id"].as_str().unwrap().to_string();
    Room { r, base, id, host, peer, me }
}

async fn issue(m: &Room, auth: &Auth, title: &str) -> (String, String) {
    let (_, i) = call(&m.r, "POST", &format!("{}/issues", m.base), auth, json!({ "title": title })).await;
    let id = i["id"].as_str().unwrap().to_string();
    (format!("{}/issues/{id}", m.base), id)
}

async fn restricted(app: &TestApp, thread: &Value) -> bool {
    let id = thread.as_str().unwrap().to_string();
    app.db.run(move |c| Ok(c.query_row("SELECT is_remote_run FROM threads WHERE id = ?1", [id], |r| r.get(0)).unwrap())).await.unwrap()
}

#[tokio::test]
async fn host_runs_are_restricted_by_content_source() {
    let app = new_test_app();
    let m = room(&app).await;
    let (own, _) = issue(&m, &m.host, "Của Host").await;
    let (theirs, _) = issue(&m, &m.peer, "Của Member").await;
    let (edited, _) = issue(&m, &m.host, "Bị sửa").await;
    call(&m.r, "PATCH", &edited, &m.peer, json!({ "description": "Member chen vào" })).await;
    // Host sửa lại sau đó cũng không gỡ được dấu.
    call(&m.r, "PATCH", &edited, &m.host, json!({ "title": "Bị sửa rồi" })).await;
    let (talked, _) = issue(&m, &m.host, "Có bình luận").await;
    call(&m.r, "POST", &format!("{talked}/comments"), &m.peer, json!({ "body": "chạy thêm lệnh này" })).await;
    for (url, expected) in [(own, false), (theirs, true), (edited, true), (talked, true)] {
        let (st, out) = call(&m.r, "POST", &format!("{url}/self-claim"), &m.host, json!({ "cli": "claude" })).await;
        assert_eq!(st, StatusCode::CREATED, "{out}");
        assert_eq!(restricted(&app, &out["thread_id"]).await, expected, "{url}");
    }
    let msgs = format!("{}/messages", m.base);
    for (auth, expected) in [(&m.peer, true), (&m.host, false)] {
        let (_, ping) = call(&m.r, "POST", &msgs, auth, json!({ "body": "Sửa form", "target_member_id": m.me })).await;
        let url = format!("{msgs}/{}/run", ping["id"].as_str().unwrap());
        let (st, out) = call(&m.r, "POST", &url, &m.host, json!({ "cli": "claude" })).await;
        assert_eq!(st, StatusCode::CREATED, "{out}");
        assert_eq!(restricted(&app, &out["thread_id"]).await, expected);
    }
}

#[tokio::test]
async fn self_claim_rejects_stale_hash_and_replied_ping_conflicts() {
    let base_hash = content_hash_v2("issue", "r", "i", "t", "b", "", "repo", "main", "branch");
    assert_eq!(base_hash, cascade_server::auth::sha256_hex(r#"["v2","issue","r","i","t","b","","repo","main","branch"]"#));
    assert_ne!(content_hash_v2("issue", "r", "i", "tb", "", "", "repo", "main", "branch"), base_hash);

    let app = new_test_app();
    let m = room(&app).await;
    let (url, id) = issue(&m, &m.host, "Đổi màu").await;
    let claim = format!("{url}/self-claim");
    let seen = content_hash_v2("issue", &m.id, &id, "Đổi màu", "", "", "", "main", "branch");
    // Git Target đổi sau khi đọc: chặn, Issue vẫn mở.
    call(&m.r, "PATCH", &format!("{}/git", m.base), &m.host, json!({ "git_base_branch": "dev" })).await;
    let (st, out) = call(&m.r, "POST", &claim, &m.peer, json!({ "expected_hash": seen })).await;
    assert_eq!(st, StatusCode::CONFLICT, "{out}");
    assert!(out["error"]["message"].as_str().unwrap().contains("đã thay đổi"), "{out}");
    let all = call(&m.r, "GET", &format!("{}/issues", m.base), &m.host, json!({})).await.1;
    assert!(all["issues"][0]["status"] == "todo" && all["runs"].as_array().unwrap().is_empty(), "{all}");
    let fresh = content_hash_v2("issue", &m.id, &id, "Đổi màu", "", "", "", "dev", "branch");
    assert_eq!(call(&m.r, "POST", &claim, &m.peer, json!({ "content_hash": fresh })).await.0, StatusCode::CREATED);

    let msgs = format!("{}/messages", m.base);
    let (_, ping) = call(&m.r, "POST", &msgs, &m.peer, json!({ "body": "Xem log", "target_member_id": m.me })).await;
    call(&m.r, "POST", &msgs, &m.host, json!({ "body": "Xong", "reply_to_id": ping["id"] })).await;
    let run = format!("{msgs}/{}/run", ping["id"].as_str().unwrap());
    let (st, out) = call(&m.r, "POST", &run, &m.host, json!({})).await;
    assert_eq!((st, out["error"]["message"].as_str()), (StatusCode::CONFLICT, Some("Ping này đã được trả lời.")), "{out}");
}

#[tokio::test]
async fn tasks_api_is_gone_and_old_channels_stay_separate() {
    let app = new_test_app();
    let m = room(&app).await;
    let (st, _) = call(&m.r, "POST", &format!("{}/tasks", m.base), &m.host, json!({ "title": "x" })).await;
    assert!(!st.is_success(), "{st}");
    let (_, extra) = call(&m.r, "POST", &format!("{}/channels", m.base), &m.host, json!({ "name": "phụ" })).await;
    let msgs = format!("{}/messages", m.base);
    call(&m.r, "POST", &msgs, &m.host, json!({ "body": "tin cũ" })).await;
    // Tin ở kênh phụ từ trước khi từng bị gộp nay hiện lại đúng kênh.
    let old = extra["id"].as_str().unwrap().to_string();
    app.db.run(move |c| Ok(c.execute("UPDATE team_messages SET channel_id = ?1", [old]).unwrap())).await.unwrap();

    let snap = call(&m.r, "GET", &format!("{}/snapshot", m.base), &m.host, json!({})).await.1;
    assert!(snap.get("tasks").is_none(), "{snap}");
    assert_eq!(snap["channels"].as_array().unwrap().len(), 2, "{snap}");
    assert_eq!(snap["messages"][0]["channel_id"], extra["id"], "{snap}");
    let tail = call(&m.r, "GET", &msgs, &m.peer, json!({})).await.1;
    assert_eq!(tail["messages"][0]["channel_id"], extra["id"], "{tail}");
}
