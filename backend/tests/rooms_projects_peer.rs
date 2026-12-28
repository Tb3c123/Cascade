//! Teams 0.30 phía máy Member: map dự án bắt buộc, `seen` cũ bị chặn, tham gia lại vẫn giữ cấu hình.
#[allow(dead_code)]
mod common;
#[allow(dead_code)]
#[path = "rooms_projects/support.rs"]
mod support;

use axum::http::StatusCode;
use cascade_server::api::build_router;
use cascade_server::state::AppState;
use common::{new_test_app, setup_active_session};
use serde_json::{json, Value};
use support::*;

#[tokio::test]
async fn member_needs_map_and_current_view_and_keeps_config_on_rejoin() {
    if std::process::Command::new("python3").arg("-V").output().is_err() {
        return eprintln!("BỎ QUA: máy không có python3 nên không gọi được Host.");
    }
    std::env::set_var("CASCADE_ALLOW_HTTP_PEER", "1");
    let (hub_app, peer_app) = (new_test_app(), new_test_app());
    let hub = hub_app.router.clone();
    let local = build_router(AppState::new(peer_app.config.clone(), peer_app.db.clone()));
    let (cookie, csrf, _) = setup_active_session(&local).await;
    let me: Auth = vec![("cookie", cookie), ("x-csrf-token", csrf)];
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host_url = format!("http://{}", listener.local_addr().unwrap());
    let served = hub.clone();
    tokio::spawn(async move { axum::serve(listener, served).await });

    let t = room(&hub).await;
    let web = project(&hub, &t, "Web").await;
    let issue = issue(&hub, &t, &web).await;
    let (_, snap) = call(&hub, "GET", &format!("{}/snapshot", t.base), &t.host, json!({})).await;
    let who = json!({ "invite_code": snap["room"]["invite_code"], "display_name": "Lan", "device_label": "PC" });
    let (_, joined) = call(&hub, "POST", &format!("{}/join", t.base), &vec![], who).await;
    let save = json!({ "host_url": host_url, "room_id": t.room_id, "room_name": "Wedding", "member_id": joined["member_id"],
        "peer_token": joined["peer_token"], "display_name": "Lan", "device_label": "PC" });
    let (_, saved) = call(&local, "POST", "/api/rooms/joined", &me, save.clone()).await;

    let seen = json!({ "title": issue["title"], "description": issue["description"], "project_id": web,
        "git": { "git_repo_url": REPO, "git_base_branch": "main", "git_push_mode": "branch" } });
    let claim = |seen: Value| json!({ "joined_room_id": saved["id"], "issue_id": issue["id"], "cli": "claude",
        "workspace_id": "sandbox", "seen": seen });
    let url = "/api/rooms/peer/self-claim";
    let (st, out) = call(&local, "POST", url, &me, claim(seen.clone())).await;
    assert!(st == StatusCode::CONFLICT && out.to_string().contains("chưa chọn thư mục"), "{out}");
    // Giao diện cũ không gửi `seen`: Host chặn.
    assert_eq!(call(&local, "POST", url, &me, claim(Value::Null)).await.0, StatusCode::CONFLICT);
    assert_eq!(status_of(&hub, &t, &issue).await, "todo");

    let map = json!({ "joined_room_id": saved["id"], "project_id": web, "workspace_id": "homenas", "host_url": "http://gia.mao" });
    assert_eq!(call(&local, "PUT", "/api/rooms/local/projects", &me, map).await.0, StatusCode::NO_CONTENT);
    let group = json!({ "joined_room_id": saved["id"], "group_label": "Khách" });
    assert_eq!(call(&local, "PUT", "/api/rooms/local/group", &me, group).await.0, StatusCode::NO_CONTENT);
    let (_, again) = call(&local, "POST", "/api/rooms/joined", &me, save).await;
    let (_, all) = call(&local, "GET", "/api/rooms", &me, json!({})).await;
    assert_eq!((all["local_projects"][0]["host_url"].as_str(), all["groups"][0]["group_label"].as_str()), (Some(host_url.as_str()), Some("Khách")), "{all}");

    let mut stale = seen.clone();
    stale["git"]["git_base_branch"] = json!("dev");
    let mut body = claim(stale);
    body["joined_room_id"] = again["id"].clone();
    assert_eq!(call(&local, "POST", url, &me, body.clone()).await.0, StatusCode::CONFLICT);
    assert_eq!(status_of(&hub, &t, &issue).await, "todo");
    body["seen"] = seen;
    let (st, out) = call(&local, "POST", url, &me, body).await;
    assert_eq!(st, StatusCode::CREATED, "{out}");
    let (_, thread) = call(&local, "GET", &format!("/api/threads/{}", out["thread_id"].as_str().unwrap()), &me, json!({})).await;
    assert!(thread.to_string().to_ascii_lowercase().contains("\"workspace_id\":\"homenas\""), "{thread}");

    // Rời phòng thì dọn sạch.
    let leave = format!("/api/rooms/joined/{}", again["id"].as_str().unwrap());
    assert_eq!(call(&local, "DELETE", &leave, &me, json!({})).await.0, StatusCode::NO_CONTENT);
    let (_, all) = call(&local, "GET", "/api/rooms", &me, json!({})).await;
    assert_eq!((all["groups"].clone(), all["local_projects"].clone()), (json!([]), json!([])), "{all}");
}
