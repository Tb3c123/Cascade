mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use common::{new_test_app, send, setup_active_session};
use http_body_util::BodyExt;
use omnichat_server::api::build_router;
use omnichat_server::config::AppConfig;
use omnichat_server::db::Db;
use omnichat_server::state::AppState;
use serde_json::json;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use tower::ServiceExt;

fn write_exec_script(path: &std::path::Path, body: &str) {
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[tokio::test]
async fn sse_failover_handshake_stop_rollover_and_quota() {
    let base = new_test_app();
    let bin_dir = base.root.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let agy_sh = bin_dir.join("agy");
    let claude_sh = bin_dir.join("claude");
    let codex_sh = bin_dir.join("codex");

    write_exec_script(&agy_sh, "#!/bin/sh\nif [ \"$1\" = \"usage\" ]; then\n  echo '{\"command\":{\"data\":{\"groups\":[{\"buckets\":[{\"id\":\"gemini-5h\",\"remaining_fraction\":0.9,\"reset_time\":\"2026-12-09T12:00:00Z\"}]}]}}}'\n  exit 0\nfi\necho 'HTTP 429 rate_limit exceeded' >&2\nexit 1\n");
    write_exec_script(&claude_sh, "#!/bin/sh\necho '{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"cl_s1\"}'\necho '{\"type\":\"stream_event\",\"event\":{\"delta\":{\"text\":\"Hello \"}}}'\necho '{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"id\":\"t1\",\"name\":\"Read\",\"input\":{\"path\":\"a\"}}]}}'\necho '{\"type\":\"stream_event\",\"event\":{\"delta\":{\"text\":\"Claude!\"}}}'\necho '{\"type\":\"result\",\"modelUsage\":{\"sonnet\":{\"inputTokens\":10,\"outputTokens\":5,\"costUSD\":0.01}}}'\n");
    write_exec_script(&codex_sh, "#!/bin/sh\nprintf '%s' \"$*\" > \"$0.args\"\nsleep 5\n");

    let codex_sess_dir = base.root.join("codex/sessions/2026/12/09");
    fs::create_dir_all(&codex_sess_dir).unwrap();
    fs::write(codex_sess_dir.join("s.jsonl"), "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"input_tokens\":100,\"output_tokens\":20}},\"rate_limits\":{\"primary\":{\"used_percent\":12.5,\"resets_at\":1796819000},\"secondary\":{\"used_percent\":4.0,\"resets_at\":1796896500},\"plan_type\":\"plus\"}}}\n").unwrap();

    let cfg = AppConfig {
        port: 8098,
        db_path: base.root.join("data/omnichat.db"),
        data_dir: base.root.join("data"),
        workspace_root: base.root.join("Workspace"),
        shared_dir: base.root.join("Workspace/shared"),
        claude_home: base.root.join("claude"),
        codex_home: base.root.join("codex"),
        agy_bin: agy_sh.to_string_lossy().to_string(),
        claude_bin: claude_sh.to_string_lossy().to_string(),
        codex_bin: codex_sh.to_string_lossy().to_string(),
        cookie_secure: false,
        static_dir: None,
        master_key: [7u8; 32],
    };
    let router = build_router(AppState::new(cfg, Db::open(&base.root.join("data/omnichat.db")).unwrap()));
    let (cookie, csrf, _) = setup_active_session(&router).await;

    // 1. Quota endpoint parses agy usage --json + codex rate_limits
    let (_, _, qbody) = send(&router, Request::get("/api/quota").header(header::COOKIE, &cookie).body(Body::empty()).unwrap()).await;
    assert_eq!(qbody["items"][0]["h5_used_pct"], 10.0);
    assert_eq!(qbody["items"][2]["h5_used_pct"], 12.5);

    // 2. Create thread -> agy 429 failovers safely to claude + streams SSE token/tool/usage/done
    let (_, _, thr) = send(&router, Request::post("/api/threads").header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &cookie).header("x-csrf-token", &csrf).body(Body::from(json!({ "title": "Test SSE", "workspace_id": "omnichat", "execution_mode": "plan" }).to_string())).unwrap()).await;
    let tid = thr["id"].as_str().unwrap();

    let (mst, _, mres) = send(&router, Request::post(format!("/api/threads/{tid}/messages")).header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &cookie).header("x-csrf-token", &csrf).body(Body::from(json!({ "content": "Hi", "cli": "agy", "auto_failover": true }).to_string())).unwrap()).await;
    assert_eq!(mst, StatusCode::ACCEPTED);
    let rid = mres["run_id"].as_str().unwrap();

    let sse_resp = router.clone().oneshot(Request::get(format!("/api/threads/{tid}/stream?run_id={rid}")).header(header::COOKIE, &cookie).body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(sse_resp.status(), StatusCode::OK);
    let sse_txt = String::from_utf8_lossy(&sse_resp.into_body().collect().await.unwrap().to_bytes()).to_string();
    assert!(sse_txt.contains("event: failover") && sse_txt.contains("event: token") && sse_txt.contains("Hello ") && sse_txt.contains("Claude!") && sse_txt.contains("event: done"));

    // 3. Switch CLI to codex (handoff injects prior turn) + Stop kills sleep process
    let (_, _, mres2) = send(&router, Request::post(format!("/api/threads/{tid}/messages")).header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &cookie).header("x-csrf-token", &csrf).body(Body::from(json!({ "content": "Review", "cli": "codex", "auto_failover": false }).to_string())).unwrap()).await;
    let rid2 = mres2["run_id"].as_str().unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(120)).await;
    let (sst, _, _) = send(&router, Request::post(format!("/api/threads/{tid}/stop")).header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &cookie).header("x-csrf-token", &csrf).body(Body::from(json!({ "run_id": rid2 }).to_string())).unwrap()).await;
    assert_eq!(sst, StatusCode::ACCEPTED);
    let sse2 = router.clone().oneshot(Request::get(format!("/api/threads/{tid}/stream?run_id={rid2}")).header(header::COOKIE, &cookie).body(Body::empty()).unwrap()).await.unwrap();
    let sse2_txt = String::from_utf8_lossy(&sse2.into_body().collect().await.unwrap().to_bytes()).to_string();
    assert!(sse2_txt.contains("event: handoff") && sse2_txt.contains("cancelled"));
    let codex_args = fs::read_to_string(codex_sh.with_file_name("codex.args")).unwrap();
    assert!(codex_args.contains("Cross-CLI Handoff") && codex_args.contains("Hello Claude!"));

    // 4. Rollover writes checkpoint.md and resets app-owned cl_s1 session
    let (rst, _, rbody) = send(&router, Request::post(format!("/api/threads/{tid}/rollover")).header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &cookie).header("x-csrf-token", &csrf).body(Body::from("{}")).unwrap()).await;
    assert_eq!(rst, StatusCode::OK);
    assert!(rbody["reset_clis"].as_array().unwrap().iter().any(|v| v == "claude"));
    assert!(base.root.join("data").join(rbody["checkpoint_ref"].as_str().unwrap()).is_file());
}
