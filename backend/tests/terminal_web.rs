//! Terminal web: tắt sẵn, bật cần TOTP, vé một lần, WebSocket nối PTY, một phiên, đóng và nhật ký.
//! Một test duy nhất vì phiên đang mở và biến môi trường là toàn cục.

#[allow(dead_code)]
mod common;
mod ws_client;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::auth::totp::totp_at_step;
use cascade_server::auth::unix_now;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;

async fn call(app: &Router, auth: &(String, String), method: &str, path: &str, body: Value) -> (StatusCode, Value) {
    let req = Request::builder().method(method).uri(path)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &auth.0)
        .header("x-csrf-token", &auth.1)
        .body(if method == "GET" { Body::empty() } else { Body::from(body.to_string()) })
        .unwrap();
    let (st, _, json) = common::send(app, req).await;
    (st, json)
}

/// Mỗi mã chỉ dùng một lần; test xóa bước đã dùng để lấy được mã của bước hiện tại.
async fn fresh_code(app: &common::TestApp, secret: &[u8]) -> String {
    app.db.run(|c| {
        c.execute("UPDATE auth_config SET last_totp_step = NULL", []).map(|_| ())
            .map_err(|e| cascade_server::error::AppError::Internal(e.to_string()))
    }).await.unwrap();
    totp_at_step(secret, unix_now() as u64 / 30).unwrap()
}

#[tokio::test]
async fn terminal_web_flow() {
    let app = common::new_test_app();
    let menu = app.root.join("menu.sh");
    fs::write(&menu, "#!/bin/sh\necho menu-ready\nread x\necho \"got:$x\"\nread y\n").unwrap();
    fs::set_permissions(&menu, fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("CASCADE_TERMINAL_MENU", &menu);
    let r = &app.router;
    let (cookie, csrf, secret) = common::setup_active_session(r).await;
    let auth = (cookie.clone(), csrf);

    let (st, v) = call(r, &auth, "GET", "/api/terminal", json!(null)).await;
    assert_eq!((st, v["enabled"].clone()), (StatusCode::OK, json!(false)));
    let (st, _) = call(r, &auth, "POST", "/api/terminal/ticket", json!({ "totp": "000000" })).await;
    assert_eq!(st, StatusCode::FORBIDDEN, "đang tắt thì không cấp vé");
    let (st, _) = call(r, &auth, "POST", "/api/terminal/settings", json!({ "enabled": true })).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED, "bật cần mã TOTP");

    let code = fresh_code(&app, &secret).await;
    let body = json!({ "enabled": true, "totp": code, "open": "login" });
    let (st, v) = call(r, &auth, "POST", "/api/terminal/settings", body).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let ticket = v["ticket"].as_str().expect("bật kèm mở thì có vé").to_string();
    let (st, _) = call(r, &auth, "POST", "/api/terminal/ticket", json!({ "totp": "1", "mode": "shell" })).await;
    assert_eq!(st, StatusCode::FORBIDDEN, "Shell đầy đủ chưa bật");

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let server = r.clone();
    tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });

    let (head, _) = ws_client::connect(&addr, "/api/terminal/ws?ticket=sai", &cookie).await;
    assert!(head.starts_with("HTTP/1.1 403"), "{head}");
    let path = format!("/api/terminal/ws?ticket={ticket}&cols=80&rows=24");
    let (head, mut ws) = ws_client::connect(&addr, &path, &cookie).await;
    assert!(head.starts_with("HTTP/1.1 101"), "{head}");
    assert!(ws_client::read_until(&mut ws, "menu-ready").await.contains("menu-ready"));
    ws_client::send(&mut ws, 2, b"hello\r").await;
    assert!(ws_client::read_until(&mut ws, "got:hello").await.contains("got:hello"));

    let (_, v) = call(r, &auth, "GET", "/api/terminal", json!(null)).await;
    assert_eq!(v["active"]["mode"], "login");
    let (head, _) = ws_client::connect(&addr, &path, &cookie).await;
    assert!(head.starts_with("HTTP/1.1 403"), "vé chỉ dùng một lần: {head}");
    let (st, _) = call(r, &auth, "POST", "/api/terminal/ticket", json!({ "totp": "1" })).await;
    assert_eq!(st, StatusCode::CONFLICT, "chỉ một phiên cùng lúc");

    let (_, v) = call(r, &auth, "POST", "/api/terminal/close", json!({})).await;
    assert_eq!(v["closed"], true);
    let tail = ws_client::read_until(&mut ws, "\"exit\"").await;
    assert!(tail.contains("hộp Quản lý CLI"), "{tail}");
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let (_, v) = call(r, &auth, "GET", "/api/terminal", json!(null)).await;
    assert!(v["active"].is_null(), "{v}");
    let events: Vec<_> = v["audit"].as_array().unwrap().iter().map(|e| e["event"].as_str().unwrap().to_string()).collect();
    assert_eq!(events, ["close", "open", "settings"]);
    let log = fs::read_to_string(app.config.data_dir.join("terminal-audit.log")).unwrap();
    assert!(!log.contains("hello"), "nhật ký không ghi nội dung gõ");

    let (st, v) = call(r, &auth, "POST", "/api/terminal/settings", json!({ "enabled": false })).await;
    assert_eq!((st, v["enabled"].clone()), (StatusCode::OK, json!(false)), "tắt không cần mã");
}
