//! `PATCH /api/settings/context-threshold`: đổi đúng một ngưỡng, có kiểm CSRF, cài đặt 0.44 vẫn đọc được.
#![cfg(unix)]
mod common;
mod inspector_rig;

use axum::http::{Method, StatusCode};
use inspector_rig::{card, rig, Rig};
use serde_json::{json, Value};

const URI: &str = "/api/settings/context-threshold";

async fn patch(r: &Rig, cli: &str, tokens: Value) -> (StatusCode, Value) {
    r.call(Method::PATCH, URI, json!({ "cli": cli, "tokens": tokens }), true).await
}

#[tokio::test]
async fn changes_one_threshold_and_keeps_the_rest() {
    let r = rig().await;
    let (_, mut old) = r.call(Method::GET, "/api/settings/orchestrator", Value::Null, false).await;
    old["quota_rotate_pct"] = json!(77);
    old["context_guard"].as_object_mut().unwrap().remove("rotate_tokens").unwrap();
    let raw = old.to_string();
    r.db(move |c| cascade_server::db::settings_repo::save_orchestrator_json(c, &raw, 1).unwrap()).await;

    let (code, out) = patch(&r, "claude", json!(120_000)).await;
    assert_eq!((code, out), (StatusCode::OK, json!({ "ok": true, "rotate_tokens": { "claude": 120_000, "codex": 0, "agy": 0 } })));
    assert_eq!(patch(&r, "agy", json!(300_000)).await.0, StatusCode::OK);
    let (_, new) = r.call(Method::GET, "/api/settings/orchestrator", Value::Null, false).await;
    old["context_guard"]["rotate_tokens"] = json!({ "claude": 120_000, "codex": 0, "agy": 300_000 });
    assert_eq!(new, old);

    let rotate = |d: &Value| card(d, "claude")["rotate"].clone();
    assert_eq!(rotate(&r.detail().await), json!({ "setting": 120_000, "limit": 120_000, "remaining": 30_000 }));
    assert_eq!(patch(&r, "claude", json!(0)).await.0, StatusCode::OK);
    assert_eq!(rotate(&r.detail().await), json!({ "setting": 0, "limit": 140_000, "remaining": 50_000 }));
}

#[tokio::test]
async fn bad_requests_change_nothing() {
    let r = rig().await;
    for (cli, tokens) in [("claude", json!(99_999)), ("claude", json!(1_000_001)), ("gemini", json!(200_000)), ("", json!(0))] {
        let (code, out) = patch(&r, cli, tokens).await;
        assert_eq!(code, StatusCode::BAD_REQUEST, "{cli} {out}");
    }
    assert!(patch(&r, "claude", json!(-1)).await.0.is_client_error());
    let (code, _) = r.call(Method::PATCH, URI, json!({ "cli": "claude", "tokens": 200_000 }), false).await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    assert_eq!(card(&r.detail().await, "claude")["rotate"]["setting"], 0);
}
