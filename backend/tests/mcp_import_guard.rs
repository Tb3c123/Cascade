//! Qua HTTP: nhập không gọi agy, bật trùng tên MCP ngoài trên agy phải xác nhận; kết quả chạy thử tự vô hiệu.

#[allow(dead_code)]
mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::api::build_router;
use cascade_server::mcp::{custom, routes};
use cascade_server::state::AppState;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;

async fn post(app: &Router, auth: &(String, String), path: &str, body: Value) -> (StatusCode, Value) {
    let req = Request::post(path).header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &auth.0)
        .header("x-csrf-token", &auth.1).body(Body::from(body.to_string())).unwrap();
    let (st, _, v) = common::send(app, req).await;
    (st, v)
}

#[tokio::test]
async fn import_skips_agy_and_enable_needs_force() {
    let app = common::new_test_app();
    let mut cfg = app.config.clone();
    let (log, agy) = (app.root.join("agy.log"), app.root.join("agy"));
    let script = format!("#!/bin/sh\necho \"$*\" >> {}\n[ \"$2\" = list ] && printf 'NAME TYPE STATUS URL\\nmine stdio enabled node\\n'\nexit 0\n", log.display());
    fs::write(&agy, script).unwrap();
    fs::set_permissions(&agy, fs::Permissions::from_mode(0o755)).unwrap();
    cfg.agy_bin = agy.to_string_lossy().into_owned();
    let router = build_router(AppState::new(cfg.clone(), app.db.clone()));
    let (cookie, csrf, _) = common::setup_active_session(&router).await;
    let auth = (cookie, csrf);
    let raw = json!({"mcpServers": {"mine": {"command": "node"}}}).to_string();
    let (st, v) = post(&router, &auth, "/api/mcp/import/preview", json!({ "json": raw })).await;
    assert_eq!((st, v["ready"][0]["id"].as_str()), (StatusCode::OK, Some("mine")));
    let (st, v) = post(&router, &auth, "/api/mcp/import/apply", json!({ "json": raw, "items": [{ "key": "mine", "id": "mine" }] })).await;
    assert_eq!((st, v["imported"].clone(), v["catalog"]["custom"][0]["enabled"].clone()), (StatusCode::OK, json!(["mine"]), json!(false)));
    assert!(!log.exists(), "nhập không được gọi agy");

    let (st, v) = post(&router, &auth, "/api/mcp/mine", json!({ "enabled": true })).await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert!(v["error"]["message"].as_str().unwrap().starts_with("external_agy_conflict"), "{v}");
    let edit = json!({ "id": "mine", "kind": "stdio", "command": "node", "enabled": true });
    assert_eq!(post(&router, &auth, "/api/mcp/custom", edit).await.0, StatusCode::CONFLICT);
    assert!(!fs::read_to_string(&log).unwrap().contains("mcp add"));
    let (st, _) = post(&router, &auth, "/api/mcp/mine", json!({ "enabled": true, "clis": ["claude"] })).await;
    assert_eq!(st, StatusCode::OK, "không bật cho agy thì không chặn");
    let (st, _) = post(&router, &auth, "/api/mcp/mine", json!({ "clis": ["agy"], "force": true })).await;
    assert_eq!(st, StatusCode::OK);
    assert!(fs::read_to_string(&log).unwrap().contains("mcp add mine -- node"));
    assert_eq!(post(&router, &auth, "/api/mcp/mine", json!({ "enabled": true })).await.0, StatusCode::OK, "đã đồng bộ");
}

const SERVER: &str = concat!(r#"while read -r l; do case "$l" in *'"id":1'*) echo '{"jsonrpc":"2.0","id":1,"result":{}}' ;; "#,
    r#"*'"id":2'*) echo '{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"ping"}]}}' ;; esac; done"#);

#[tokio::test]
async fn last_probe_drops_when_config_changes() {
    let app = common::new_test_app();
    let c = &app.config;
    let save = |arg: &str| {
        let v = json!({"id": "probe-me", "kind": "stdio", "command": "sh", "args": ["-c", SERVER, arg]});
        custom::upsert(c, serde_json::from_value(v).unwrap()).unwrap();
    };
    let badge = || routes::view(c)["custom"][0]["last_probe"].clone();
    save("v1");
    assert!(badge().is_null());
    let r = cascade_server::mcp::probe::test(c, "probe-me").await.unwrap();
    assert!(r.ok && r.tested_at > 0 && !r.slow_codex, "{:?}", r.error);
    assert_eq!((badge()["tools"].clone(), badge()["duration_ms"].clone()), (json!(["ping"]), json!(r.duration_ms)));
    assert!(badge().get("error").is_none());
    save("v2");
    assert!(badge().is_null());
}
