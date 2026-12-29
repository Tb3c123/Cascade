//! 0.42.0 (C2): presence thật theo nhịp tim, `hold` của ping và poller không bị phòng chết chặn.
#[allow(dead_code)]
mod common;

use axum::{body::Body, http::{header, Request, StatusCode}, Router};
use cascade_server::api::build_router;
use cascade_server::db::Db;
use cascade_server::rooms::peer_runtime::poller::{spawn_round, InFlight};
use cascade_server::state::AppState;
use common::{new_test_app, send, setup_active_session, TestApp};
use serde_json::{json, Value};
use std::time::Duration;

type Auth = Vec<(&'static str, String)>;

async fn call(app: &Router, method: &str, url: &str, auth: &Auth, body: Value) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(url).header(header::CONTENT_TYPE, "application/json");
    for (k, v) in auth { b = b.header(*k, v); }
    let (st, _, out) = send(app, b.body(Body::from(body.to_string())).unwrap()).await;
    (st, out)
}

async fn login(app: &Router) -> Auth {
    let (cookie, csrf, _) = setup_active_session(app).await;
    vec![("cookie", cookie), ("x-csrf-token", csrf)]
}

struct Room { app: TestApp, st: AppState, r: Router, base: String, host: Auth, peer: Auth, joined: Value, me: String }

async fn room() -> Room {
    let app = new_test_app();
    let st = AppState::new(app.config.clone(), app.db.clone());
    let r = build_router(st.clone());
    let host = login(&r).await;
    let (_, snap) = call(&r, "POST", "/api/rooms", &host, json!({ "name": "Wedding" })).await;
    let base = format!("/api/rooms/{}", snap["room"]["id"].as_str().unwrap());
    let who = json!({ "invite_code": snap["room"]["invite_code"], "display_name": "Minh", "device_label": "Mac" });
    let (_, joined) = call(&r, "POST", &format!("{base}/join"), &vec![], who).await;
    let peer: Auth = vec![("authorization", format!("Bearer {}", joined["peer_token"].as_str().unwrap()))];
    let me = joined["member_id"].as_str().unwrap().to_string();
    Room { app, st, r, base, host, peer, joined, me }
}

async fn member(m: &Room, id: &str) -> Value {
    let (_, snap) = call(&m.r, "GET", &format!("{}/snapshot", m.base), &m.host, json!({})).await;
    snap["members"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap().clone()
}

async fn sql(db: &Db, text: &'static str) {
    db.run(move |c| { c.execute_batch(text).unwrap(); Ok(()) }).await.unwrap();
}

#[tokio::test]
async fn presence_follows_heartbeat_not_browser_tab() {
    let m = room().await;
    let url = format!("{}/presence", m.base);
    // Máy 0.41 chưa từng gửi nhịp tim: còn dựa vào WebSocket.
    assert_eq!(member(&m, &m.me).await["status"], "offline");
    let room_id = m.base.rsplit('/').next().unwrap();
    let (mut rx, tab) = m.st.rooms.join(room_id, &m.me);
    assert_eq!(member(&m, &m.me).await["status"], "online");

    let (status, out) = call(&m.r, "PATCH", &url, &m.peer, json!({ "presence": "away", "ai_mode": "away_plan" })).await;
    assert_eq!((status, out["status"].as_str(), out["ai_mode"].as_str()), (StatusCode::OK, Some("away"), Some("away_plan")), "{out}");
    assert!(out["runtime_seen_at"].as_i64().is_some() && out["id"] == m.me.as_str());
    let events: Vec<Value> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert!(events.iter().any(|e| e["type"] == "member_updated" && e["member"]["status"] == "away"), "{events:?}");
    drop(tab);
    assert_eq!(member(&m, &m.me).await["status"], "away", "đóng tab vẫn còn");
    let (_, beat) = call(&m.r, "PATCH", &url, &m.peer, json!({})).await;
    assert_eq!((beat["presence"].as_str(), beat["ai_mode"].as_str()), (Some("away"), Some("away_plan")));
    for bad in [json!({ "presence": "offline" }), json!({ "ai_mode": "auto" })] {
        assert_eq!(call(&m.r, "PATCH", &url, &m.peer, bad).await.0, StatusCode::BAD_REQUEST);
    }

    sql(&m.app.db, "UPDATE team_members SET runtime_seen_at = runtime_seen_at - 61 WHERE role = 'member';").await;
    let (_, _tab) = m.st.rooms.join(room_id, &m.me);
    assert_eq!(member(&m, &m.me).await["status"], "offline", "poller ngừng thì tab mở cũng không cứu");
    let (_, host) = call(&m.r, "PATCH", &url, &m.host, json!({ "presence": "busy" })).await;
    assert_eq!((host["role"].as_str(), host["status"].as_str()), (Some("host"), Some("busy")));
    assert_eq!(member(&m, &m.me).await["presence"], "away", "chỉ sửa chính mình");
}

#[tokio::test]
async fn hold_is_kept_without_replying_and_old_payload_still_works() {
    let m = room().await;
    let msg = json!({ "body": "làm giúp", "target_member_id": m.me, "target_kind": "ai" });
    let (_, sent) = call(&m.r, "POST", &format!("{}/messages", m.base), &m.host, msg).await;
    let url = format!("{}/messages/{}/status", m.base, sent["id"].as_str().unwrap());
    let patch = |body: Value| call(&m.r, "PATCH", &url, &m.peer, body);
    let (_, held) = patch(json!({ "ping_status": "acked", "hold": "plan_ready" })).await;
    assert_eq!((held["ping_status"].as_str(), held["hold"].as_str()), (Some("acked"), Some("plan_ready")), "{held}");
    assert_eq!(patch(json!({ "ping_status": "acked", "hold": "x" })).await.0, StatusCode::BAD_REQUEST);
    let (_, list) = call(&m.r, "GET", &format!("{}/messages", m.base), &m.peer, json!({})).await;
    assert_eq!((list["messages"][0]["hold"].as_str(), list["ai_halted_at"].is_null()), (Some("plan_ready"), true));
    assert_eq!(list["features"], json!(["presence_v2", "ai_hold"]));
    assert_eq!(patch(json!({ "ping_status": "acked" })).await.1["hold"], "plan_ready");
    let (status, working) = patch(json!({ "ping_status": "working" })).await;
    assert_eq!((status, working["hold"].as_str()), (StatusCode::OK, Some("")), "{working}");
}

#[tokio::test]
async fn dead_host_does_not_delay_other_rooms() {
    if std::process::Command::new("python3").arg("-V").output().is_err() {
        return eprintln!("BỎ QUA: máy không có python3 nên không gọi được Host.");
    }
    std::env::set_var("CASCADE_ALLOW_HTTP_PEER", "1");
    let m = room().await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let served = m.r.clone();
    tokio::spawn(async move { axum::serve(listener, served).await });
    // Nhận kết nối TCP nhưng không bao giờ trả lời.
    let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let app = new_test_app();
    let st = AppState::new(app.config.clone(), app.db.clone());
    let r = build_router(st.clone());
    let me = login(&r).await;
    for (host_url, room_id) in [(format!("http://{}", dead.local_addr().unwrap()), "dead"), (url, m.base.rsplit('/').next().unwrap())] {
        let join = json!({ "host_url": host_url, "room_id": room_id, "room_name": room_id, "member_id": m.joined["member_id"],
            "peer_token": m.joined["peer_token"], "display_name": "Minh", "device_label": "Mac" });
        assert_eq!(call(&r, "POST", "/api/rooms/joined", &me, join).await.0, StatusCode::CREATED);
    }
    let msg = json!({ "body": "làm giúp", "target_member_id": m.me, "target_kind": "ai" });
    let (_, sent) = call(&m.r, "POST", &format!("{}/messages", m.base), &m.host, msg).await;
    let busy = InFlight::default();
    for round in 0..2 {
        sql(&m.app.db, "UPDATE team_members SET runtime_seen_at = NULL;").await;
        spawn_round(&st, &busy).await.unwrap();
        let mut seen = false;
        for _ in 0..80 {
            seen = member(&m, &m.me).await["runtime_seen_at"].is_i64();
            if seen { break; }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(seen, "vòng {round}: phòng sống phải có nhịp tim trước khi phòng chết hết hạn");
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    let row: (String, String) = app.db.run(|c| {
        Ok(c.query_row("SELECT sender_member_id, channel_id FROM team_peer_pings", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap())
    }).await.unwrap();
    assert_eq!((row.0.as_str(), row.1.as_str()), (sent["member_id"].as_str().unwrap(), sent["channel_id"].as_str().unwrap()));
}
