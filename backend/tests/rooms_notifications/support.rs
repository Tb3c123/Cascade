//! Đồ dùng chung: node Cascade có CLI `claude` giả, gọi API, vào phòng.
use crate::common::{send, setup_active_session, TestApp};
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::api::build_router;
use cascade_server::state::AppState;
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;

pub type Auth = Vec<(&'static str, String)>;

pub async fn call(app: &Router, method: &str, url: &str, auth: &Auth, body: Value) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(url).header(header::CONTENT_TYPE, "application/json");
    for (k, v) in auth { b = b.header(*k, v); }
    let (st, _, out) = send(app, b.body(Body::from(body.to_string())).unwrap()).await;
    (st, out)
}

pub async fn node(app: &TestApp) -> (AppState, Router, Auth) {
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

/// Tạo phòng trên Host; trả `(đường dẫn gốc, snapshot)`.
pub async fn room(hub: &Router, host: &Auth) -> (String, Value) {
    let (_, snap) = call(hub, "POST", "/api/rooms", host, json!({ "name": "Wedding" })).await;
    (format!("/api/rooms/{}", snap["room"]["id"].as_str().unwrap()), snap)
}

/// Vào phòng bằng mã mời; trả `(mã thành viên, peer token, header Bearer)`.
pub async fn join(hub: &Router, base: &str, snap: &Value) -> (String, String, Auth) {
    let who = json!({ "invite_code": snap["room"]["invite_code"], "display_name": "Minh", "device_label": "Mac" });
    let (status, out) = call(hub, "POST", &format!("{base}/join"), &vec![], who).await;
    assert_eq!(status, StatusCode::OK, "{out}");
    let token = out["peer_token"].as_str().unwrap().to_string();
    (out["member_id"].as_str().unwrap().into(), token.clone(), vec![("authorization", format!("Bearer {token}"))])
}

pub async fn post(app: &Router, base: &str, auth: &Auth, body: Value) -> Value {
    let (status, out) = call(app, "POST", &format!("{base}/messages"), auth, body).await;
    assert_eq!(status, StatusCode::CREATED, "{out}");
    out
}

pub async fn bells(app: &Router, auth: &Auth) -> Value {
    let (status, out) = call(app, "GET", "/api/notifications", auth, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{out}");
    out
}

/// `kind` của các thông báo, cũ trước.
pub fn kinds(list: &Value) -> Vec<String> {
    list["items"].as_array().unwrap().iter().rev().map(|n| n["kind"].as_str().unwrap().into()).collect()
}
