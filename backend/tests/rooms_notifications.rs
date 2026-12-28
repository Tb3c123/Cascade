//! Chuông thông báo và nhãn Người vs AI: phía Host, phía Member (cần `python3`) và lượt chat.
#[allow(dead_code)]
mod common;
#[path = "rooms_notifications/support.rs"]
mod support;

use axum::http::StatusCode;
use cascade_server::rooms::peer_runtime::poller::poll_once;
use common::new_test_app;
use serde_json::{json, Value};
use std::time::Duration;
use support::*;

#[tokio::test]
async fn host_bells_others_and_marks_read() {
    let app = new_test_app();
    let (_, hub, host) = node(&app).await;
    let (base, snap) = room(&hub, &host).await;
    let host_id = snap["members"][0]["id"].clone();
    let (_, _, peer) = join(&hub, &base, &snap).await;

    let mine = post(&hub, &base, &host, json!({ "body": "Chào cả nhà" })).await;
    assert_eq!(bells(&hub, &host).await["items"], json!([]), "tin của chính mình không báo");
    post(&hub, &base, &peer, json!({ "body": "a".repeat(300) })).await;
    let human = post(&hub, &base, &peer, json!({ "body": "Họp 15h", "target_member_id": host_id, "target_kind": "human" })).await;
    assert_eq!((human["target_kind"].as_str(), human["kind"].as_str()), (Some("human"), Some("chat")));
    let reply = post(&hub, &base, &peer, json!({ "body": "Ok nhé", "reply_to_id": mine["id"] })).await;
    assert_eq!((reply["kind"].as_str(), &reply["reply_to_member_id"]), (Some("chat"), &host_id), "người rep không phải AI");
    let ai = post(&hub, &base, &peer, json!({ "body": "Xong", "kind": "ai", "target_member_id": host_id, "target_kind": "ai" })).await;
    let stored = call(&hub, "GET", &format!("{base}/messages"), &host, json!({})).await.1["messages"].clone();
    let found = stored.as_array().unwrap().iter().find(|m| m["id"] == ai["id"]).unwrap();
    assert_eq!((found["kind"].as_str(), found["target_kind"].as_str()), (Some("ai"), Some("ai")));
    for bad in [json!({ "body": "x", "kind": "comment" }), json!({ "body": "x", "target_kind": "robot" })] {
        assert_eq!(call(&hub, "POST", &format!("{base}/messages"), &peer, bad).await.0, StatusCode::BAD_REQUEST);
    }

    let list = bells(&hub, &host).await;
    assert_eq!(kinds(&list), ["message", "ping", "reply", "ping"]);
    assert_eq!((list["unread"].as_i64(), &list["latest_id"]), (Some(4), &list["items"][0]["id"]));
    assert_eq!(list["items"][3]["body"].as_str().unwrap().chars().count(), 200);
    assert_eq!(list["items"][0]["title"], "@ping từ AI của Minh ở # Chung · Phân việc");
    assert_eq!(call(&hub, "GET", "/api/notifications", &peer, json!({})).await.0, StatusCode::UNAUTHORIZED);

    let url = "/api/notifications/read";
    let second = list["items"][2]["id"].clone();
    assert_eq!(call(&hub, "POST", url, &host, json!({ "up_to_id": second })).await.1["unread"], 2);
    for bad in [json!({}), json!({ "up_to_id": 1, "ids": [1] }), json!({ "room_id": "x" })] {
        assert_eq!(call(&hub, "POST", url, &host, bad).await.0, StatusCode::BAD_REQUEST);
    }
    assert_eq!(call(&hub, "POST", url, &host, json!({ "ids": [list["items"][0]["id"]] })).await.1["unread"], 1);
    let channel = json!({ "host_url": "", "room_id": snap["room"]["id"], "channel_id": mine["channel_id"] });
    assert_eq!(call(&hub, "POST", url, &host, channel).await.1["unread"], 0);
    assert_eq!(call(&hub, "DELETE", &base, &host, json!({})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(bells(&hub, &host).await["items"], json!([]), "xóa phòng thì dọn thông báo");
}

#[tokio::test]
async fn finished_turn_bells_until_thread_deleted() {
    let app = new_test_app();
    let (_, hub, me) = node(&app).await;
    let (_, thread) = call(&hub, "POST", "/api/threads", &me, json!({ "title": "Sửa tab" })).await;
    let url = format!("/api/threads/{}", thread["id"].as_str().unwrap());
    call(&hub, "POST", &format!("{url}/messages"), &me, json!({ "content": "làm đi", "cli": "claude" })).await;
    let mut list = Value::Null;
    for _ in 0..200 {
        list = bells(&hub, &me).await;
        if list["unread"] == 1 { break; }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let n = &list["items"][0];
    assert_eq!((n["kind"].as_str(), n["body"].as_str(), &n["thread_id"]), (Some("run_done"), Some("Sửa tab"), &thread["id"]), "{list}");
    let read = call(&hub, "POST", "/api/notifications/read", &me, json!({ "thread_id": thread["id"] })).await.1;
    assert_eq!(read["unread"], 0);
    assert_eq!(call(&hub, "DELETE", &url, &me, json!({})).await.0, StatusCode::OK);
    assert_eq!(bells(&hub, &me).await["items"], json!([]));
}

#[tokio::test]
async fn member_skips_history_on_join_and_rejoin() {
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
    let (base, snap) = room(&hub, &host).await;
    post(&hub, &base, &host, json!({ "body": "Tin cũ" })).await;
    let (member_id, token, peer) = join(&hub, &base, &snap).await;
    let save = json!({ "host_url": host_url, "room_id": snap["room"]["id"], "room_name": "Wedding",
        "member_id": member_id, "peer_token": token, "display_name": "Minh", "device_label": "Mac" });
    let (_, saved) = call(&local, "POST", "/api/rooms/joined", &me, save.clone()).await;
    poll_once(&st).await.unwrap();
    assert_eq!(bells(&local, &me).await["items"], json!([]), "vào phòng không báo tin cũ");

    let own = post(&hub, &base, &peer, json!({ "body": "Của tôi" })).await;
    post(&hub, &base, &host, json!({ "body": "Tin mới" })).await;
    post(&hub, &base, &host, json!({ "body": "Nhắn người", "target_member_id": member_id, "target_kind": "human" })).await;
    let ai = post(&hub, &base, &host, json!({ "body": "Giao AI", "target_member_id": member_id, "target_kind": "ai" })).await;
    post(&hub, &base, &host, json!({ "body": "Rep", "reply_to_id": own["id"] })).await;
    poll_once(&st).await.unwrap();
    let list = bells(&local, &me).await;
    assert_eq!(kinds(&list), ["message", "ping", "ping", "reply"], "{list}");
    assert_eq!(list["items"][0]["title"], "Lead trả lời bạn ở # Chung · Phân việc");
    assert_eq!(list["items"][0]["host_url"], host_url.as_str());
    let pings = call(&local, "GET", "/api/rooms/peer/pings", &me, json!({})).await.1["items"].clone();
    assert_eq!((pings.as_array().unwrap().len(), &pings[0]["msg_id"]), (1, &ai["id"]), "nhắn người không đòi chạy AI");

    let leave = format!("/api/rooms/joined/{}", saved["id"].as_str().unwrap());
    assert_eq!(call(&local, "DELETE", &leave, &me, json!({})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(bells(&local, &me).await["items"], json!([]), "rời phòng thì dọn");
    call(&local, "POST", "/api/rooms/joined", &me, save).await;
    poll_once(&st).await.unwrap();
    assert_eq!(bells(&local, &me).await["items"], json!([]), "vào lại không báo tin cũ");
}
