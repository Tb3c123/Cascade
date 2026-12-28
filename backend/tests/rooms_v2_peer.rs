//! Teams v2 đầu-cuối (CLI `claude` giả): Host tự nhận, Member kéo ping và tự nhận việc qua HTTP rồi rep kênh chung.
#[allow(dead_code)]
mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::api::build_router;
use cascade_server::rooms::peer_runtime::poller::poll_once;
use cascade_server::state::AppState;
use common::{new_test_app, send, setup_active_session, TestApp};
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

type Auth = Vec<(&'static str, String)>;

async fn call(app: &Router, method: &str, url: &str, auth: &Auth, body: Value) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(url).header(header::CONTENT_TYPE, "application/json");
    for (k, v) in auth { b = b.header(*k, v); }
    let (st, _, out) = send(app, b.body(Body::from(body.to_string())).unwrap()).await;
    (st, out)
}

/// Cascade dùng CLI giả trả lời "Xong"; kèm phiên đăng nhập.
async fn node(app: &TestApp) -> (AppState, Router, Auth) {
    let bin = app.root.join("claude-bin");
    let script = "#!/bin/sh\n[ \"$1\" = auth ] && exit 0\n\
        echo '{\"type\":\"stream_event\",\"event\":{\"delta\":{\"text\":\"Xong việc\"}}}'\necho '{\"type\":\"result\"}'\n";
    std::fs::write(&bin, script).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut cfg = app.config.clone();
    cfg.claude_bin = bin.to_string_lossy().into_owned();
    let st = AppState::new(cfg, app.db.clone());
    let router = build_router(st.clone());
    let (cookie, csrf, _) = setup_active_session(&router).await;
    (st, router, vec![("cookie", cookie), ("x-csrf-token", csrf)])
}

/// Chờ tới khi kênh chung có tin thỏa điều kiện.
async fn wait_message(r: &Router, base: &str, auth: &Auth, found: impl Fn(&Value) -> bool) -> Vec<Value> {
    for _ in 0..300 {
        let list = call(r, "GET", &format!("{base}/messages"), auth, json!({})).await.1;
        let all = list["messages"].as_array().unwrap().clone();
        if all.iter().any(&found) { return all; }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("không thấy tin mong đợi");
}

#[tokio::test]
async fn host_and_member_run_their_own_work() {
    if std::process::Command::new("python3").arg("-V").output().is_err() {
        return eprintln!("BỎ QUA: máy không có python3 nên không gọi được Host.");
    }
    std::env::set_var("CASCADE_ALLOW_HTTP_PEER", "1");
    let (hub_app, peer_app) = (new_test_app(), new_test_app());
    let (_, hub, host) = node(&hub_app).await;
    let (st, local, me) = node(&peer_app).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host_url = format!("http://{}", listener.local_addr().unwrap());
    let served = hub.clone();
    tokio::spawn(async move { axum::serve(listener, served).await });

    let (_, snap) = call(&hub, "POST", "/api/rooms", &host, json!({ "name": "Wedding" })).await;
    let room_id = snap["room"]["id"].as_str().unwrap().to_string();
    let base = format!("/api/rooms/{room_id}");
    let who = json!({ "invite_code": snap["room"]["invite_code"], "display_name": "Minh", "device_label": "Mac" });
    let (_, joined) = call(&hub, "POST", &format!("{base}/join"), &vec![], who).await;
    let save = json!({ "host_url": host_url, "room_id": room_id, "room_name": "Wedding", "member_id": joined["member_id"],
        "peer_token": joined["peer_token"], "display_name": "Minh", "device_label": "Mac" });
    let (_, saved) = call(&local, "POST", "/api/rooms/joined", &me, save).await;
    let issue = |title: &str| json!({ "title": title });
    let (_, first) = call(&hub, "POST", &format!("{base}/issues"), &host, issue("Việc của Host")).await;
    let (_, side) = call(&hub, "POST", &format!("{base}/channels"), &host, json!({ "name": "mobile" })).await;
    let mut theirs = issue("Việc của Member");
    theirs["channel_id"] = side["id"].clone();
    let (_, second) = call(&hub, "POST", &format!("{base}/issues"), &host, theirs).await;

    // Host tự nhận và chạy tại chỗ.
    let url = format!("{base}/issues/{}/self-claim", first["id"].as_str().unwrap());
    let (status, out) = call(&hub, "POST", &url, &host, json!({ "cli": "claude" })).await;
    assert_eq!(status, StatusCode::CREATED, "{out}");
    assert!(out["thread_id"].as_str().unwrap().starts_with("thr_"), "{out}");
    wait_message(&hub, &base, &host, |m| m["body"].as_str().unwrap().starts_with("WED-1 đã làm xong")).await;

    // Member kéo ping, báo đã nhận rồi để máy mình tự làm.
    let ping = json!({ "channel_id": side["id"], "body": "Sửa form RSVP", "target_member_id": joined["member_id"] });
    let (_, ping) = call(&hub, "POST", &format!("{base}/messages"), &host, ping).await;
    poll_once(&st).await.unwrap();
    let items = call(&local, "GET", "/api/rooms/peer/pings", &me, json!({})).await.1["items"].clone();
    assert_eq!((items.as_array().unwrap().len(), &items[0]["msg_id"]), (1, &ping["id"]), "{items}");
    let all = wait_message(&hub, &base, &host, |m| m["id"] == ping["id"]).await;
    assert_eq!(all.iter().find(|m| m["id"] == ping["id"]).unwrap()["ping_status"], "acked");
    let run = format!("/api/rooms/peer/pings/{}/run", ping["id"].as_str().unwrap());
    let project = json!({ "cli": "claude", "workspace_id": "sandbox" });
    let (status, out) = call(&local, "POST", &run, &me, project.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{out}");
    let all = wait_message(&hub, &base, &host, |m| m["reply_to_id"] == ping["id"]).await;
    assert_eq!(all.iter().find(|m| m["id"] == ping["id"]).unwrap()["ping_status"], "replied");
    assert_eq!(all.iter().find(|m| m["reply_to_id"] == ping["id"]).unwrap()["channel_id"], side["id"], "{all:?}");

    // Member tự nhận Issue còn mở.
    let mut claim = project;
    claim["joined_room_id"] = saved["id"].clone();
    claim["issue_id"] = second["id"].clone();
    let (status, out) = call(&local, "POST", "/api/rooms/peer/self-claim", &me, claim.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{out}");
    let done = wait_message(&hub, &base, &host, |m| m["body"].as_str().unwrap().starts_with("WED-2 đã làm xong")).await;
    assert!(done.iter().any(|m| m["body"].as_str().unwrap().starts_with("WED-2") && m["channel_id"] == side["id"]), "{done:?}");
    let all = call(&hub, "GET", &format!("{base}/issues"), &host, json!({})).await.1;
    assert!(all["issues"].as_array().unwrap().iter().all(|i| i["status"] == "in_review"), "{all}");
    assert_eq!(call(&local, "POST", "/api/rooms/peer/self-claim", &me, claim).await.0, StatusCode::CONFLICT);
}
