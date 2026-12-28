//! Trạng thái tự cập nhật: ghi nguyên tử, tệp hỏng về mặc định, API đúng khuôn và không còn route commit.

mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::kit::state;
use serde_json::{json, Value};

#[tokio::test]
async fn state_is_atomic_and_api_hides_git() {
    let app = common::new_test_app();
    let cfg = app.config.clone();
    let first = state::load(&cfg);
    assert!(first.auto && first.checked_at.is_none());

    std::thread::scope(|s| {
        for i in 0..8 {
            let cfg = &cfg;
            s.spawn(move || state::modify(cfg, |k| k.conflict_files += i).unwrap());
        }
    });
    assert_eq!(state::load(&cfg).conflict_files, 28, "không mất lượt ghi nào");
    assert!(!cfg.data_dir.join("kit_update.json.tmp").exists());
    std::fs::write(cfg.data_dir.join("kit_update.json"), "{hỏng").unwrap();
    assert_eq!(state::load(&cfg), state::KitUpdate::default());

    let (cookie, csrf, _) = common::setup_active_session(&app.router).await;
    let call = |method: &str, uri: &str, body: Value| {
        let req = Request::builder().method(method).uri(uri).header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &cookie).header("x-csrf-token", &csrf).body(Body::from(body.to_string())).unwrap();
        common::send(&app.router, req)
    };
    let (st, _, body) = call("POST", "/api/kit/auto", json!({ "enabled": false })).await;
    assert_eq!((st, body["auto"].clone()), (StatusCode::OK, false.into()));
    let (st, _, body) = call("GET", "/api/kit/status", Value::Null).await;
    assert_eq!(st, StatusCode::OK);
    let mut keys: Vec<&str> = body.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["auto", "checked_at", "conflict_files", "message", "state", "sync_error", "updated_at"]);
    let (st, _, body) = call("POST", "/api/kit/update", Value::Null).await;
    assert_eq!((st, body["updated"].clone(), body["files"].clone()), (StatusCode::OK, false.into(), 0.into()));
    assert_eq!(body["auto"], false, "kiểm tra tay không bật lại tự cập nhật");
    let (st, _, _) = call("POST", "/api/kit/commit", json!({ "message": "x" })).await;
    assert!(matches!(st, StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED), "{st}");
}
