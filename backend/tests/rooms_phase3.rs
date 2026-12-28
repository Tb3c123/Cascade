//! Pha 3: đã ngừng auto-claim, lịch không còn gắn phòng, `@mention` không tạo vòng lặp.
#[allow(dead_code)]
mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::api::build_router;
use cascade_server::rooms::peer_runtime::poller::poll_once;
use cascade_server::scheduler::worker;
use cascade_server::state::AppState;
use common::{new_test_app, send, setup_active_session};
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

/// Phòng có Agent "Marcus" thuộc máy Member.
struct Room { id: String, base: String, host: Auth, peer: Auth, joined: Value, agent: String }

async fn room(r: &Router) -> Room {
    let host = login(r).await;
    let (_, snap) = call(r, "POST", "/api/rooms", &host, json!({ "name": "Wedding" })).await;
    let id = snap["room"]["id"].as_str().unwrap().to_string();
    let base = format!("/api/rooms/{id}");
    let who = json!({ "invite_code": snap["room"]["invite_code"], "display_name": "Minh", "device_label": "Mac" });
    let (_, joined) = call(r, "POST", &format!("{base}/join"), &vec![], who).await;
    let peer: Auth = vec![("authorization", format!("Bearer {}", joined["peer_token"].as_str().unwrap()))];
    let (_, agent) = call(r, "POST", &format!("{base}/agents"), &peer, json!({ "name": "Marcus" })).await;
    let agent = agent["id"].as_str().unwrap().to_string();
    Room { id, base, host, peer, joined, agent }
}

async fn issue(r: &Router, m: &Room, title: &str) -> String {
    let (_, i) = call(r, "POST", &format!("{}/issues", m.base), &m.host, json!({ "title": title })).await;
    format!("{}/issues/{}", m.base, i["id"].as_str().unwrap())
}

#[tokio::test]
async fn saved_auto_claim_no_longer_runs_anything() {
    std::env::set_var("CASCADE_ALLOW_HTTP_PEER", "1");
    let (hub, app) = (new_test_app(), new_test_app());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host_url = format!("http://{}", listener.local_addr().unwrap());
    let served = hub.router.clone();
    tokio::spawn(async move { axum::serve(listener, served).await });
    let m = room(&hub.router).await;

    let st = AppState::new(app.config.clone(), app.db.clone());
    let r = build_router(st.clone());
    let me = login(&r).await;
    let join = json!({ "host_url": host_url, "room_id": m.id, "room_name": "Wedding", "member_id": m.joined["member_id"],
        "peer_token": m.joined["peer_token"], "display_name": "Minh", "device_label": "Mac" });
    let (_, joined) = call(&r, "POST", "/api/rooms/joined", &me, join).await;
    // Cấu hình cũ còn bật `auto_claim` thì vòng kéo vẫn không được tự nhận.
    let cfg = format!("/api/rooms/peer/agents/{}/{}", joined["id"].as_str().unwrap(), m.agent);
    let on = json!({ "auto_claim": true, "execution_mode": "plan", "workspace_id": "cascade" });
    assert_eq!(call(&r, "PUT", &cfg, &me, on).await.0, StatusCode::OK);

    if std::process::Command::new("python3").arg("-V").output().is_err() {
        return eprintln!("BỎ QUA phần kéo hàng đợi: máy không có python3 nên không gọi được Host.");
    }
    for title in ["Một", "Hai"] {
        let url = issue(&hub.router, &m, title).await;
        call(&hub.router, "POST", &format!("{url}/runs"), &m.host, json!({ "agent_id": m.agent })).await;
    }
    poll_once(&st).await.unwrap();
    let used: i64 = app.db.run(|c| Ok(c.query_row("SELECT COUNT(*) FROM team_local_runs", [], |r| r.get(0)).unwrap())).await.unwrap();
    assert_eq!(used, 0);
    let inbox = call(&r, "GET", "/api/rooms/peer/inbox", &me, json!({})).await.1;
    assert_eq!(inbox["items"].as_array().unwrap().len(), 2, "mọi lượt chờ duyệt tay: {inbox}");
}

#[tokio::test]
async fn legacy_room_schedule_is_paused_on_boot_and_never_reaches_the_room() {
    let app = new_test_app();
    let st = AppState::new(app.config.clone(), app.db.clone());
    let r = build_router(st.clone());
    let m = room(&r).await;
    let body = json!({ "title": "Rà SEO", "prompt": "Kiểm tra thẻ meta", "cli": "claude", "cron_expr": "0 8 * * *", "room_id": m.id, "agent_id": m.agent });
    let (code, out) = call(&r, "POST", "/api/schedules", &m.host, body).await;
    assert_eq!(code, StatusCode::CREATED, "API cũ gửi thừa trường vẫn được nhận: {out}");
    assert!(out["item"].get("room_id").is_none() && out["item"].get("agent_id").is_none(), "{out}");
    let id = out["item"]["id"].as_str().unwrap().to_string();
    let saved = || app.db.run(|c| Ok(c.query_row("SELECT room_id || agent_id, enabled, next_run_at FROM schedules", [],
        |x| Ok((x.get::<_, String>(0)?, x.get::<_, bool>(1)?, x.get::<_, Option<i64>>(2)?))).unwrap()));
    assert_eq!(saved().await.unwrap().0, "");

    // Dựng lại lịch cũ còn gắn phòng rồi khởi động scheduler.
    let (room_id, agent_id) = (m.id.clone(), m.agent.clone());
    app.db.run(move |c| { c.execute("UPDATE schedules SET room_id = ?1, agent_id = ?2", [room_id, agent_id]).unwrap(); Ok(()) }).await.unwrap();
    worker::spawn_scheduler(st.clone());
    let paused = async { while saved().await.unwrap().1 { tokio::time::sleep(Duration::from_millis(10)).await; } };
    tokio::time::timeout(Duration::from_secs(5), paused).await.expect("lịch gắn phòng phải bị tạm tắt");
    assert_eq!(saved().await.unwrap().2, None);

    // Chạy tay đi đường CLI thường (ở đây CLI không tồn tại), không tạo Issue trong phòng.
    let _ = worker::execute_schedule(st, id.clone()).await;
    let all = call(&r, "GET", &format!("{}/issues", m.base), &m.host, json!({})).await.1;
    assert!(all["issues"].as_array().unwrap().is_empty(), "{all}");

    // Bật lại thì dấu phòng cũ được xóa, lần khởi động sau không tắt nữa.
    let (code, out) = call(&r, "PATCH", &format!("/api/schedules/{id}"), &m.host, json!({ "enabled": true, "room_id": m.id })).await;
    assert_eq!(code, StatusCode::OK, "{out}");
    let now = saved().await.unwrap();
    assert_eq!((now.0.as_str(), now.1), ("", true));
}

#[tokio::test]
async fn mention_wakes_agent_once_and_never_from_an_agent() {
    let app = new_test_app();
    let r = &app.router;
    let m = room(r).await;
    let url = issue(r, &m, "Đổi màu").await;
    let comments = format!("{url}/comments");
    let say = |by_agent: bool| json!({ "body": "Dùng màu xanh", "mention_agent_ids": [m.agent, m.agent], "author_is_agent": by_agent });
    let count = |v: &Value| v["triggered_run_ids"].as_array().unwrap().len();

    let (_, looped) = call(r, "POST", &comments, &m.host, say(true)).await;
    assert_eq!(count(&looped), 0, "{looped}");
    let (_, first) = call(r, "POST", &comments, &m.host, say(false)).await;
    assert_eq!((count(&first), first["comment"]["body"].as_str()), (1, Some("Dùng màu xanh")), "{first}");
    let (_, again) = call(r, "POST", &comments, &m.host, say(false)).await;
    assert_eq!(count(&again), 0, "{again}");
    // Ghi chú đi kèm mô tả để máy nhận đọc được trước khi duyệt.
    let queued = call(r, "GET", &format!("{}/runs/queued", m.base), &m.peer, json!({})).await.1;
    assert!(queued["items"][0]["description"].as_str().unwrap().contains("Dùng màu xanh"), "{queued}");
    let claim = format!("{}/runs/{}/claim", m.base, first["triggered_run_ids"][0].as_str().unwrap());
    let claimed = call(r, "POST", &claim, &m.peer, json!({})).await.1;
    assert_eq!((&claimed["content_hash"], &claimed["issue"]["description"]), (&queued["items"][0]["content_hash"], &queued["items"][0]["description"]), "{claimed}");

    // Member không đánh thức được Agent của Host.
    let (_, own) = call(r, "POST", &format!("{}/agents", m.base), &m.host, json!({ "name": "Chủ nhà" })).await;
    let other = format!("{}/comments", issue(r, &m, "Khác").await);
    let (_, out) = call(r, "POST", &other, &m.peer, json!({ "body": "chạy đi", "mention_agent_ids": [own["id"]] })).await;
    assert_eq!(count(&out), 0, "{out}");
}
