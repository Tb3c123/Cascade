//! Bấm Wrap-up nhiều lần chỉ ra một chat tiếp nối.

use cascade_server::orchestrator::rollover_guard::RolloverLocks;

#[test]
fn second_click_is_refused_while_running() {
    let locks = RolloverLocks::default();
    let first = locks.acquire("t1").expect("lần đầu");
    assert!(locks.acquire("t1").is_err(), "bấm dồn phải bị từ chối");
    assert!(locks.acquire("t2").is_ok(), "thread khác không bị ảnh hưởng");
    drop(first);
    assert!(locks.acquire("t1").is_ok(), "xong thì mở khóa");
}

mod common;

use axum::body::Body;
use axum::http::{header, Request};
use common::{new_test_app, send, setup_active_session};
use serde_json::json;

#[tokio::test]
async fn repeated_wrap_up_returns_the_same_chat() {
    let base = new_test_app();
    let router = base.router.clone();
    let (cookie, csrf, _) = setup_active_session(&router).await;
    let post = |uri: String, body: serde_json::Value| {
        Request::post(uri).header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &cookie)
            .header("x-csrf-token", &csrf).body(Body::from(body.to_string())).unwrap()
    };
    let (_, _, thread) = send(&router, post("/api/threads".into(), json!({ "title": "Gốc" }))).await;
    let uri = format!("/api/threads/{}/rollover", thread["id"].as_str().unwrap());
    let (_, _, first) = send(&router, post(uri.clone(), json!({}))).await;
    let (_, _, second) = send(&router, post(uri.clone(), json!({}))).await;
    assert!(first["new_thread"]["id"].is_string(), "{first}");
    assert_eq!(first["new_thread"]["id"], second["new_thread"]["id"], "{second}");
}
