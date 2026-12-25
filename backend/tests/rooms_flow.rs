//! Teams Room: tạo phòng, tham gia bằng mã mời, chat/việc, quyền truy cập, CORS và WebSocket.
mod common;
mod ws_client;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::api::build_router;
use cascade_server::state::AppState;
use common::{new_test_app, send, setup_active_session};
use serde_json::{json, Value};

type Auth = Vec<(&'static str, String)>;

async fn call(app: &Router, method: &str, url: &str, auth: &Auth, body: Value) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(url).header(header::CONTENT_TYPE, "application/json");
    for (k, v) in auth {
        b = b.header(*k, v);
    }
    let (st, _, out) = send(app, b.body(Body::from(body.to_string())).unwrap()).await;
    (st, out)
}

#[tokio::test]
async fn host_and_member_share_a_room() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let host: Auth = vec![("cookie", cookie), ("x-csrf-token", csrf)];
    let anon: Auth = vec![];
    let r = &app.router;

    let (st, snap) = call(r, "POST", "/api/rooms", &host, json!({ "name": "Wedding" })).await;
    assert_eq!(st, StatusCode::CREATED, "{snap}");
    let room = snap["room"]["id"].as_str().unwrap().to_string();
    let code = snap["room"]["invite_code"].as_str().unwrap().to_string();
    let channel = snap["channels"][0]["id"].clone();
    assert!(room.starts_with("rm_") && code.starts_with("TEAM-") && code.len() == 14);
    let base = format!("/api/rooms/{room}");

    let who = |c: &str| json!({ "invite_code": c, "display_name": "Minh", "device_label": "Mac" });
    let (bad, _) = call(r, "POST", &format!("{base}/join"), &anon, who("TEAM-0000-0000")).await;
    assert_eq!(bad, StatusCode::FORBIDDEN);
    let (st, joined) = call(r, "POST", &format!("{base}/join"), &anon, who(&code)).await;
    assert_eq!(st, StatusCode::OK, "{joined}");
    assert!(joined["snapshot"]["room"].get("invite_code").is_none());
    let member: Auth = vec![("authorization", format!("Bearer {}", joined["peer_token"].as_str().unwrap()))];

    let (st, seen) = call(r, "GET", &format!("{base}/snapshot"), &member, json!({})).await;
    assert_eq!(st, StatusCode::OK);
    assert!(seen["room"].get("invite_code").is_none());
    assert!(!seen.to_string().contains("token"), "lộ token: {seen}");

    let msg = json!({ "channel_id": channel, "body": "Xong rồi", "branch": "fix/rsvp" });
    assert_eq!(call(r, "POST", &format!("{base}/messages"), &member, msg).await.0, StatusCode::CREATED);
    let evil = json!({ "channel_id": channel, "body": "x", "report_url": "javascript:alert(1)" });
    assert_eq!(call(r, "POST", &format!("{base}/messages"), &member, evil).await.0, StatusCode::BAD_REQUEST);
    let (st, task) = call(r, "POST", &format!("{base}/tasks"), &member, json!({ "title": "Form RSVP" })).await;
    assert_eq!(st, StatusCode::CREATED);
    let task_url = format!("{base}/tasks/{}", task["id"].as_str().unwrap());
    let (st, done) = call(r, "PATCH", &task_url, &member, json!({ "status": "done" })).await;
    assert_eq!((st, done["title"].as_str()), (StatusCode::OK, Some("Form RSVP")));

    let (_, full) = call(r, "GET", &format!("{base}/snapshot"), &host, json!({})).await;
    assert_eq!(full["room"]["invite_code"], code.as_str());
    assert_eq!(full["messages"][0]["sender_name"], "Minh");
    assert_eq!(full["tasks"][0]["status"], "done");
    assert_eq!(full["members"].as_array().unwrap().len(), 2);

    // Member không có quyền của Host; thiếu hoặc sai token bị từ chối.
    assert_eq!(call(r, "DELETE", &base, &member, json!({})).await.0, StatusCode::UNAUTHORIZED);
    let fake: Auth = vec![("authorization", "Bearer sai".into())];
    assert_eq!(call(r, "GET", &format!("{base}/snapshot"), &fake, json!({})).await.0, StatusCode::UNAUTHORIZED);

    let pre = Request::options(format!("{base}/messages")).body(Body::empty()).unwrap();
    let (st, hdr, _) = send(r, pre).await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    assert_eq!(hdr.get(header::ACCESS_CONTROL_ALLOW_ORIGIN).unwrap(), "*");

    let saved = json!({ "host_url": "https://host.example/", "room_id": room, "room_name": "Wedding",
        "member_id": "mb_1", "peer_token": "t", "display_name": "Minh", "device_label": "Mac" });
    let (st, row) = call(r, "POST", "/api/rooms/joined", &host, saved).await;
    assert_eq!((st, row["host_url"].as_str()), (StatusCode::CREATED, Some("https://host.example")));
    let (_, list) = call(r, "GET", "/api/rooms", &host, json!({})).await;
    assert_eq!((list["hosted"].as_array().unwrap().len(), list["joined"].as_array().unwrap().len()), (1, 1));
    let gone = format!("/api/rooms/joined/{}", row["id"].as_str().unwrap());
    assert_eq!(call(r, "DELETE", &gone, &host, json!({})).await.0, StatusCode::NO_CONTENT);

    assert_eq!(call(r, "DELETE", &base, &host, json!({})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(call(r, "GET", &format!("{base}/snapshot"), &member, json!({})).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn websocket_keeps_presence_per_tab_and_pushes_events() {
    let app = new_test_app();
    let router = build_router(AppState::new(app.config.clone(), app.db.clone()));
    let (cookie, csrf, _) = setup_active_session(&router).await;
    let host: Auth = vec![("cookie", cookie.clone()), ("x-csrf-token", csrf)];
    let (_, snap) = call(&router, "POST", "/api/rooms", &host, json!({ "name": "WS" })).await;
    let room = snap["room"]["id"].as_str().unwrap().to_string();
    let base = format!("/api/rooms/{room}");
    let who = json!({ "invite_code": snap["room"]["invite_code"], "display_name": "A", "device_label": "PC" });
    let (_, joined) = call(&router, "POST", &format!("{base}/join"), &vec![], who).await;
    let (id, token) = (joined["member_id"].as_str().unwrap(), joined["peer_token"].as_str().unwrap());

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let served = router.clone();
    tokio::spawn(async move { axum::serve(listener, served).await.unwrap() });
    let path = format!("/ws/rooms/{room}");

    let (denied, _) = ws_client::connect(&addr, &format!("{path}?token=sai"), "").await;
    assert!(denied.contains("401"), "{denied}");
    let (head, mut watcher) = ws_client::connect(&addr, &path, &cookie).await;
    assert!(head.contains("101"), "{head}");
    ws_client::read_until(&mut watcher, "presence").await;
    let url = format!("{path}?token={token}");
    let (_, tab1) = ws_client::connect(&addr, &url, "").await;
    ws_client::read_until(&mut watcher, id).await;
    let (_, mut tab2) = ws_client::connect(&addr, &url, "").await;
    ws_client::read_until(&mut tab2, id).await;
    drop(tab1);
    let task = json!({ "title": "Việc mới" });
    call(&router, "POST", &format!("{base}/tasks"), &host, task).await;
    ws_client::read_until(&mut watcher, "task_upserted").await;
    let (_, now) = call(&router, "GET", &format!("{base}/snapshot"), &host, json!({})).await;
    assert!(now["online_member_ids"].as_array().unwrap().contains(&json!(id)), "{now}");
    drop(tab2);
    let mut left = false;
    for _ in 0..50 {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let (_, s) = call(&router, "GET", &format!("{base}/snapshot"), &host, json!({})).await;
        left = !s["online_member_ids"].as_array().unwrap().contains(&json!(id));
        if left { break; }
    }
    assert!(left, "thành viên vẫn online sau khi đóng hết tab");
}
