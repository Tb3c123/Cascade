mod common;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::api::build_router;
use cascade_server::db::crew_repo::{self, PlanInput};
use cascade_server::db::usage_repo::latest_models;
use cascade_server::state::AppState;
use common::{new_test_app, send};
use serde_json::{json, Value};
use std::{fs, os::unix::fs::PermissionsExt};

const FAKE_CLAUDE: &str = r#"#!/bin/sh
echo '{"type":"stream_event","event":{"delta":{"text":"xong"}}}'
echo '{"type":"result","modelUsage":{"sonnet":{"inputTokens":10,"outputTokens":5,"costUSD":0.01}}}'
"#;

#[tokio::test]
async fn worker_usage_is_counted_in_the_calling_crew_thread() {
    let app = new_test_app();
    let bin = app.root.join("claude-gia");
    fs::write(&bin, FAKE_CLAUDE).unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    let mut cfg = app.config.clone();
    cfg.claude_bin = bin.to_string_lossy().into_owned();
    app.db.run(|c| {
        c.execute_batch("INSERT INTO threads (id, title, created_at, updated_at) VALUES ('goc', 'Lead', 1, 1);
            INSERT INTO threads (id, title, workspace_id, agent_role, created_at, updated_at) VALUES ('dich', 'QA', 'ws', 'dev-qa', 1, 1);
            INSERT INTO messages (id, thread_id, seq, run_id, role, content, status, created_at)
              VALUES ('m1', 'goc', 1, 'r', 'assistant', '', 'complete', 1);").unwrap();
        let plan: PlanInput = serde_json::from_value(json!({ "title": "API",
            "members": [{ "role": "backend", "cli": "claude" }] })).unwrap();
        crew_repo::propose(c, "goc", plan, cascade_server::auth::unix_now())
    }).await.unwrap();
    let st = AppState::new(cfg, app.db.clone());
    let (token, router) = (st.internal_token.clone(), build_router(st));
    let delegate = |extra: Value| {
        let mut body = json!({ "cli": "claude", "role": "dev-qa", "prompt": "x", "model": "sonnet", "thread_id": "goc", "run_id": "r" });
        body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        let req = Request::post("/internal/delegate").header(header::CONTENT_TYPE, "application/json")
            .header("x-internal-token", &token).body(Body::from(body.to_string())).unwrap();
        let router = router.clone();
        async move {
            let (code, _, out) = send(&router, req).await;
            assert_eq!((code, &out["ok"]), (StatusCode::OK, &json!(true)), "{out}");
            out
        }
    };
    delegate(json!({ "message_id": "m1" })).await;
    let out = delegate(json!({ "message_id": "m1", "workspace_id": "ws" })).await;
    assert_eq!(out["target_thread_id"], "dich");
    // Tin không có thật và thiếu run_id: vẫn ghi usage, chỉ không gắn vào Thread nào.
    delegate(json!({ "message_id": "khong-co", "run_id": "" })).await;
    // Thread đích mà không có tin gốc: tính cho Thread đích.
    delegate(json!({ "workspace_id": "ws" })).await;

    app.db.run(|c| {
        let usage = crew_repo::get_latest(c, "goc")?.unwrap().usage;
        assert_eq!((usage.runs, usage.input_tokens, usage.output_tokens, usage.cost_usd), (2, 20, 10, 0.02));
        let count = |sql: &str| c.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!(count("SELECT COUNT(*) FROM cli_usage_events WHERE model = 'sonnet' AND source = 'stream'"), 4);
        assert_eq!(count("SELECT COUNT(*) FROM cli_usage_events WHERE message_id IS NULL"), 1);
        assert_eq!(count("SELECT COUNT(*) FROM cli_usage_events u JOIN messages m ON m.id = u.message_id WHERE m.thread_id = 'dich'"), 1);
        // Model của worker không được coi là model của chat gốc.
        assert!(latest_models(c, "goc")?.is_empty());
        Ok(())
    }).await.unwrap();
}
