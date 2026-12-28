//! 0.29.0 phía Peer với Host giả kiểu 0.28: tự kiểm hash sau khi nhận, không báo "đã làm xong" khi Host từ chối, ping đã trả lời.
#[allow(dead_code)]
mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use cascade_server::api::build_router;
use cascade_server::db::rooms::work::peer::content_hash_v2;
use cascade_server::rooms::peer_runtime::poller::poll_once;
use cascade_server::state::AppState;
use common::{new_test_app, send, setup_active_session};
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Auth = Vec<(&'static str, String)>;
/// Những gì Host giả nhận được; `bool` là ping đã được máy khác trả lời.
type Seen = Arc<Mutex<(Vec<(&'static str, Value)>, bool)>>;

async fn call(app: &Router, method: &str, url: &str, auth: &Auth, body: Value) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(url).header(header::CONTENT_TYPE, "application/json");
    for (k, v) in auth { b = b.header(*k, v); }
    let (st, _, out) = send(app, b.body(Body::from(body.to_string())).unwrap()).await;
    (st, out)
}

fn keep(seen: &Seen, kind: &'static str, body: Value) {
    seen.lock().unwrap().0.push((kind, body));
}

fn fake_host(seen: Seen) -> Router {
    let git = json!({ "git_repo_url": "", "git_base_branch": "main", "git_push_mode": "local" });
    let (g, s1, s2, s3, s4) = (git.clone(), seen.clone(), seen.clone(), seen.clone(), seen.clone());
    Router::new()
        .route("/api/rooms/rm_1/issues/is_1/self-claim", post(move |Json(body): Json<Value>| async move {
            keep(&s1, "claim", body);
            let issue = json!({ "id": "is_1", "code": "WED-1", "title": "Đổi màu", "description": "Bản mới", "channel_id": "ch_viec" });
            (StatusCode::CREATED, Json(json!({ "run": { "id": "tr_1" }, "issue": issue, "git": g })))
        }))
        .route("/api/rooms/rm_1/runs/tr_1/progress", post(|| async { Json(json!({})) }))
        .route("/api/rooms/rm_1/runs/tr_1/finish", post(move |Json(body): Json<Value>| async move {
            let cancelled = body["status"] == "cancelled";
            keep(&s2, "finish", body);
            (if cancelled { StatusCode::OK } else { StatusCode::CONFLICT }, Json(json!({})))
        }))
        .route("/api/rooms/rm_1/messages", get(move || async move {
            let status = if s4.lock().unwrap().1 { "replied" } else { "sent" };
            let ping = json!({ "id": "msg_1", "seq": 1, "body": "Sửa form", "target_member_id": "mb_1", "ping_status": status });
            Json(json!({ "messages": [ping], "git": git }))
        }).post(move |Json(body): Json<Value>| async move { keep(&s3, "message", body); (StatusCode::CREATED, Json(json!({}))) }))
        .route("/api/rooms/rm_1/messages/msg_1/status", axum::routing::patch(|| async { Json(json!({})) }))
        .route("/api/rooms/rm_1/runs/queued", get(|| async { Json(json!({ "items": [] })) }))
}

#[tokio::test]
async fn peer_checks_what_it_read_and_trusts_only_accepted_results() {
    if std::process::Command::new("python3").arg("-V").output().is_err() {
        return eprintln!("BỎ QUA: máy không có python3 nên không gọi được Host.");
    }
    std::env::set_var("CASCADE_ALLOW_HTTP_PEER", "1");
    let seen: Seen = Arc::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host_url = format!("http://{}", listener.local_addr().unwrap());
    let served = fake_host(seen.clone());
    tokio::spawn(async move { axum::serve(listener, served).await });

    let app = new_test_app();
    let bin = app.root.join("claude-bin");
    std::fs::write(&bin, "#!/bin/sh\n[ \"$1\" = auth ] && exit 0\necho '{\"type\":\"result\"}'\n").unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut cfg = app.config.clone();
    cfg.claude_bin = bin.to_string_lossy().into_owned();
    let st = AppState::new(cfg, app.db.clone());
    let r = build_router(st.clone());
    let (cookie, csrf, _) = setup_active_session(&r).await;
    let me: Auth = vec![("cookie", cookie), ("x-csrf-token", csrf)];
    let join = json!({ "host_url": host_url, "room_id": "rm_1", "room_name": "Wedding", "member_id": "mb_1",
        "peer_token": "t", "display_name": "Minh", "device_label": "Mac" });
    let (_, joined) = call(&r, "POST", "/api/rooms/joined", &me, join).await;

    let git = json!({ "git_repo_url": "", "git_base_branch": "main", "git_push_mode": "local" });
    let mut claim = json!({ "joined_room_id": joined["id"], "issue_id": "is_1", "cli": "claude", "workspace_id": "sandbox",
        "seen": { "title": "Đổi màu", "description": "Bản cũ", "git": git } });
    let (status, out) = call(&r, "POST", "/api/rooms/peer/self-claim", &me, claim.clone()).await;
    assert_eq!(status, StatusCode::CONFLICT, "{out}");
    let old = content_hash_v2("issue", "rm_1", "is_1", "Đổi màu", "Bản cũ", "", "", "main", "local");
    let got = seen.lock().unwrap().0.clone();
    assert_eq!((got[0].1["expected_hash"].as_str(), got[1].1["status"].as_str()), (Some(old.as_str()), Some("cancelled")), "{got:?}");

    claim["seen"]["description"] = json!("Bản mới");
    let (status, out) = call(&r, "POST", "/api/rooms/peer/self-claim", &me, claim).await;
    assert_eq!(status, StatusCode::CREATED, "{out}");
    let mut said = String::new();
    for _ in 0..300 {
        if let Some((_, m)) = seen.lock().unwrap().0.iter().find(|(k, _)| *k == "message") {
            assert_eq!(m["channel_id"], "ch_viec", "{m}");
            said = m["body"].as_str().unwrap().to_string();
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(said.starts_with("WED-1 chưa làm xong: Máy chủ không nhận"), "{said}");

    // Ping: nội dung đang xem lệch thì 409 và nhả chỗ; đã được trả lời trên Host thì báo riêng.
    poll_once(&st).await.unwrap();
    let run = "/api/rooms/peer/pings/msg_1/run";
    let stale = json!({ "cli": "claude", "seen": { "body": "Sửa form", "git": { "git_base_branch": "dev" } } });
    let (status, out) = call(&r, "POST", run, &me, stale).await;
    assert_eq!(status, StatusCode::CONFLICT, "{out}");
    assert!(out["error"]["message"].as_str().unwrap().contains("đã thay đổi"), "{out}");
    seen.lock().unwrap().1 = true;
    for _ in 0..2 {
        let (status, out) = call(&r, "POST", run, &me, json!({ "cli": "claude" })).await;
        assert_eq!((status, out["error"]["message"].as_str()), (StatusCode::CONFLICT, Some("Ping này đã được trả lời.")), "{out}");
    }
}
