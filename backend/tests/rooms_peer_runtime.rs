//! Pha 2: hàng đợi cho Agent của máy khác, nhận nguyên tử, lease, duyệt theo content hash, Run bị hạn chế.
#[allow(dead_code)]
mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::api::build_router;
use cascade_server::db::rooms::work::peer::expire_stale_leases;
use cascade_server::rooms::peer_runtime::{http::check_url, poller::poll_once};
use cascade_server::runner::RunSpec;
use cascade_server::state::AppState;
use common::{new_test_app, send, setup_active_session};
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

async fn login(app: &Router) -> Auth {
    let (cookie, csrf, _) = setup_active_session(app).await;
    vec![("cookie", cookie), ("x-csrf-token", csrf)]
}

/// Phòng có một Agent thuộc máy Member và một lượt đang xếp hàng.
struct Room { base: String, host: Auth, peer: Auth, joined: Value, issue: String, runs: String, agent: Value, run: Value }

async fn room(r: &Router) -> Room {
    let host = login(r).await;
    let (_, snap) = call(r, "POST", "/api/rooms", &host, json!({ "name": "Wedding" })).await;
    let base = format!("/api/rooms/{}", snap["room"]["id"].as_str().unwrap());
    let who = json!({ "invite_code": snap["room"]["invite_code"], "display_name": "Minh", "device_label": "Mac" });
    let (_, joined) = call(r, "POST", &format!("{base}/join"), &vec![], who).await;
    let peer: Auth = vec![("authorization", format!("Bearer {}", joined["peer_token"].as_str().unwrap()))];
    let (_, agent) = call(r, "POST", &format!("{base}/agents"), &peer, json!({ "name": "Marcus" })).await;
    let (_, issue) = call(r, "POST", &format!("{base}/issues"), &host, json!({ "title": "Đổi màu", "description": "Cũ" })).await;
    let issue = format!("{base}/issues/{}", issue["id"].as_str().unwrap());
    let runs = format!("{issue}/runs");
    let (st, run) = call(r, "POST", &runs, &host, json!({ "agent_id": agent["id"] })).await;
    assert_eq!((st, run["status"].as_str(), run["thread_id"].as_str()), (StatusCode::CREATED, Some("queued"), Some("")), "{run}");
    Room { base, host, peer, joined, issue, runs, agent, run }
}

#[tokio::test]
async fn only_one_claim_wins_and_stale_lease_fails() {
    let app = new_test_app();
    let (r, m) = (&app.router, room(&app.router).await);
    let queued = call(r, "GET", &format!("{}/runs/queued", m.base), &m.peer, json!({})).await.1;
    assert_eq!(queued["items"][0]["run_id"], m.run["id"], "{queued}");
    let claim = format!("{}/runs/{}/claim", m.base, m.run["id"].as_str().unwrap());
    assert_eq!(call(r, "POST", &claim, &m.host, json!({})).await.0, StatusCode::FORBIDDEN);
    let (a, b) = tokio::join!(call(r, "POST", &claim, &m.peer, json!({})), call(r, "POST", &claim, &m.peer, json!({})));
    assert_eq!(a.0.as_u16() + b.0.as_u16(), 200 + 409, "{a:?} {b:?}");

    let now = cascade_server::auth::unix_now();
    assert!(app.db.run(move |c| expire_stale_leases(c, now)).await.unwrap().is_empty());
    let dead = app.db.run(move |c| expire_stale_leases(c, now + 120)).await.unwrap();
    assert_eq!((dead[0].0.status.as_str(), dead[0].1.status.as_str()), ("failed", "todo"));
    assert!(dead[0].0.error.contains("lease expired"));
}

#[test]
fn remote_run_is_restricted_and_http_is_refused() {
    let mut spec = RunSpec {
        thread_id: "t".into(), workspace_id: Some("ws".into()), cli: "claude".into(), model: String::new(), effort: String::new(),
        execution_mode: "auto".into(), cwd: "/tmp".into(), attach_shared_dir: true, native_session_id: None,
        thread_title: "T".into(), prompt: String::new(), ephemeral: false, bwrap_ready: false, dispatch_depth: 0,
        internal_token: "bi-mat".into(), run_id: "r".into(), message_id: "m".into(), strict_read_only: false,
    };
    spec.restrict(false);
    assert!(spec.attach_shared_dir && !spec.is_restricted());
    spec.restrict(true);
    assert_eq!((spec.internal_token.as_str(), spec.attach_shared_dir, spec.dispatch_depth), ("", false, 1));
    assert!(spec.is_restricted());
    std::env::set_var("CASCADE_ALLOW_HTTP_PEER", "1");
    assert!(check_url("http://example.com").is_err() && check_url("http://127.0.0.1@example.com/x").is_err());
    assert!(check_url("https://example.com").is_ok() && check_url("http://127.0.0.1:8098/x").is_ok());
}

#[tokio::test]
async fn member_approves_exactly_what_was_read() {
    if std::process::Command::new("python3").arg("-V").output().is_err() {
        return eprintln!("BỎ QUA: máy không có python3 nên không gọi được Host.");
    }
    std::env::set_var("CASCADE_ALLOW_HTTP_PEER", "1");
    std::env::set_var("CASCADE_MCP_SCRIPT", concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/cascade_context_mcp.py"));
    let (hub, app) = (new_test_app(), new_test_app());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host_url = format!("http://{}", listener.local_addr().unwrap());
    let served = hub.router.clone();
    tokio::spawn(async move { axum::serve(listener, served).await });
    let m = room(&hub.router).await;

    let (bin, dump) = (app.root.join("claude-bin"), app.root.join("dump"));
    let script = format!("#!/bin/sh\n[ \"$1\" = auth ] && exit 0\n{{ env; echo \"$@\"; }} > {}\nmkdir -p .ai\necho '<h1>Xong</h1>' > .ai/REPORT-WED-1.html\n\
        echo '{{\"type\":\"stream_event\",\"event\":{{\"delta\":{{\"text\":\"Xong, xem .ai/REPORT-WED-1.html\"}}}}}}'\necho '{{\"type\":\"result\"}}'\n", dump.display());
    std::fs::write(&bin, script).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut cfg = app.config.clone();
    cfg.claude_bin = bin.to_string_lossy().into_owned();
    let st = AppState::new(cfg, app.db.clone());
    let (r, token) = (build_router(st.clone()), st.internal_token.clone());
    let me = login(&r).await;
    let join = json!({ "host_url": host_url, "room_id": m.base.rsplit('/').next(), "room_name": "Wedding",
        "member_id": m.joined["member_id"], "peer_token": m.joined["peer_token"], "display_name": "Minh", "device_label": "Mac" });
    assert_eq!(call(&r, "POST", "/api/rooms/joined", &me, join).await.0, StatusCode::CREATED);

    let pull = || async {
        poll_once(&st).await.unwrap();
        call(&r, "GET", "/api/rooms/peer/inbox", &me, json!({})).await.1["items"][0].clone()
    };
    let approve = |item: &Value| {
        let url = format!("/api/rooms/peer/inbox/{}/approve", item["run_id"].as_str().unwrap());
        (url, json!({ "cli": "claude", "content_hash": item["content_hash"] }))
    };
    // Host sửa Issue sau khi Member đã đọc: chặn và hủy lượt.
    let (url, body) = approve(&pull().await);
    call(&hub.router, "PATCH", &m.issue, &m.host, json!({ "description": "Đã bị sửa" })).await;
    let (status, out) = call(&r, "POST", &url, &me, body).await;
    assert_eq!(status, StatusCode::CONFLICT, "{out}");
    assert!(!dump.exists(), "CLI không được chạy");

    let (_, again) = call(&hub.router, "POST", &m.runs, &m.host, json!({ "agent_id": m.agent["id"] })).await;
    let (url, body) = approve(&pull().await);
    let (status, out) = call(&r, "POST", &url, &me, body).await;
    assert_eq!(status, StatusCode::CREATED, "{out}");
    let mut done = Value::Null;
    for _ in 0..300 {
        let all = call(&hub.router, "GET", &format!("{}/issues", m.base), &m.host, json!({})).await.1;
        let run = all["runs"].as_array().unwrap().iter().find(|x| x["id"] == again["id"]).unwrap().clone();
        if run["status"] != "running" {
            done = json!({ "run": run, "issue": all["issues"][0] });
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!((done["run"]["status"].as_str(), done["issue"]["status"].as_str()), (Some("completed"), Some("in_review")), "{done}");
    assert!(done["issue"]["report_url"].as_str().unwrap().contains("/artifacts/art_"), "{done}");
    let seen = std::fs::read_to_string(&dump).unwrap();
    assert!(!seen.contains(&token) && !seen.contains("CASCADE_INTERNAL_TOKEN"), "lộ token");
    assert!(!seen.contains(app.config.shared_dir.to_str().unwrap()), "lộ shared");
}
