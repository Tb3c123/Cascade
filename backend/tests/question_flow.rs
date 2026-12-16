mod common;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::api::build_router;
use cascade_server::config::AppConfig;
use cascade_server::db::Db;
use cascade_server::state::AppState;
use common::{new_test_app, send, setup_active_session};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use tower::ServiceExt;

/// Thẻ text bị cắt giữa hai delta, option dạng chuỗi.
const FAKE_CLAUDE: &str = r#"#!/bin/sh
cat <<'OUT'
{"type":"stream_event","event":{"delta":{"text":"Trước [CASCADE_QUESTION]{\"questions\":[{\"question\":\"Q?\","}}}
{"type":"stream_event","event":{"delta":{"text":"\"options\":[\"Có\",\"Không\"]}]}[/CASCADE_QUESTION] sau"}}}
OUT
"#;

#[tokio::test]
async fn question_card_is_normalized_for_stream_history_and_mcp() {
    let base = new_test_app();
    let claude = base.root.join("claude.sh");
    fs::write(&claude, FAKE_CLAUDE).unwrap();
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    let cfg = AppConfig {
        port: 8098, db_path: base.root.join("data/cascade.db"), data_dir: base.root.join("data"),
        workspace_root: base.root.join("Workspace"), shared_dir: base.root.join("Workspace/shared"),
        claude_home: base.root.join("claude"), codex_home: base.root.join("codex"),
        agy_bin: "nonexistent-agy-bin".into(), claude_bin: claude.to_string_lossy().into_owned(),
        codex_bin: "nonexistent-codex-bin".into(), cookie_secure: false, static_dir: None, master_key: [7u8; 32],
    };
    let router = build_router(AppState::new(cfg.clone(), Db::open(&cfg.db_path).unwrap()));
    let (cookie, csrf, _) = setup_active_session(&router).await;
    let post = |url: String, body: Value| Request::post(url).header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie).header("x-csrf-token", &csrf).body(Body::from(body.to_string())).unwrap();
    let get = |url: String| Request::get(url).header(header::COOKIE, &cookie).body(Body::empty()).unwrap();

    let (_, _, thr) = send(&router, post("/api/threads".into(), json!({ "title": "Q" }))).await;
    let tid = thr["id"].as_str().unwrap();
    let (st, _, run) = send(&router, post(format!("/api/threads/{tid}/messages"), json!({ "content": "Hi", "cli": "claude" }))).await;
    assert_eq!(st, StatusCode::ACCEPTED);
    let rid = run["run_id"].as_str().unwrap();
    let resp = router.clone().oneshot(get(format!("/api/threads/{tid}/stream?run_id={rid}"))).await.unwrap();
    let sse = String::from_utf8_lossy(&resp.into_body().collect().await.unwrap().to_bytes()).into_owned();
    let event = sse.split("event: question\n").nth(1).expect("question event");
    let data: Value = serde_json::from_str(event.lines().find_map(|l| l.strip_prefix("data: ")).unwrap()).unwrap();
    assert_eq!(data["question"]["questions"][0]["options"][1]["label"], "Không");

    let (_, _, page) = send(&router, get(format!("/api/threads/{tid}/messages"))).await;
    let content = page["items"].as_array().unwrap().iter().find(|m| m["role"] == "assistant").unwrap()["content"].as_str().unwrap().to_string();
    assert!(content.starts_with("Trước ") && content.ends_with(" sau"), "{content}");
    assert!(content.contains(r#""label":"Có""#), "{content}");

    let token = fs::read_to_string(cfg.data_dir.join("internal_token")).unwrap();
    let ask = |tok: &str, question: Value| Request::post("/internal/question").header(header::CONTENT_TYPE, "application/json")
        .header("x-internal-token", tok).body(Body::from(json!({ "run_id": "gone", "question": question }).to_string())).unwrap();
    let good = json!({ "questions": [{ "question": "Q?", "options": ["A"] }] });
    assert_eq!(send(&router, ask("sai", good.clone())).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(send(&router, ask(&token, json!({ "questions": [{}] }))).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(send(&router, ask(&token, good)).await.0, StatusCode::NOT_FOUND);
}
