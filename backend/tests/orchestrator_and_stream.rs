mod common;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use common::{new_test_app, send, setup_active_session};
use http_body_util::BodyExt;
use cascade_server::api::build_router;
use cascade_server::config::AppConfig;
use cascade_server::db::Db;
use cascade_server::state::AppState;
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
        db_path: base.root.join("data/cascade.db"),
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
    let context_dir = cfg.data_dir.join("workspaces/cascade");
    fs::create_dir_all(&context_dir).unwrap();
    fs::write(context_dir.join("checkpoint.md"), "Earlier context").unwrap();
    let mut spec = cascade_server::runner::RunSpec {
        thread_id: "thr_test".into(), workspace_id: Some("cascade".into()), cli: "agy".into(),
        model: "gemini-4-hydrogen".into(), effort: "medium".into(), execution_mode: "plan".into(),
        cwd: cfg.workspace_root.clone(), attach_shared_dir: true, native_session_id: None,
        thread_title: "Test".into(), prompt: "Hi".into(), ephemeral: false, bwrap_ready: false, dispatch_depth: 0, internal_token: String::new(), run_id: String::new(), message_id: String::new(), strict_read_only: false,
    };
    for (model, effort, expected, separate) in [
        ("gemini-4-hydrogen", "medium", "gemini-4-hydrogen-medium", false),
        ("gemini-4-neon-low", "medium", "gemini-4-neon-low", true),
        ("gemini-4-neon-medium", "low", "gemini-4-neon-medium", true),
        ("gemini-4-neon-xhigh", "low", "gemini-4-neon-xhigh", true),
        ("gemini-4-neon-high", "low", "gemini-4-neon-high", true),
        ("gemini-pro-orchestrator-neon", "medium", "gemini-pro-orchestrator-neon", true),
        ("gemini-4-neon", "", "gemini-4-neon", false),
        ("", "low", "", true),
    ] {
        spec.model = model.into();
        spec.effort = effort.into();
        let args = cascade_server::runner::agy::build_args(&cfg, &spec);
        assert_eq!(args.windows(2).find(|a| a[0] == "--model").map(|a| a[1].as_str()).unwrap_or(""), expected);
        assert_eq!(args.iter().any(|a| a == "--effort"), separate);
        assert!(args.windows(2).any(|a| a[0] == "--add-dir" && a[1] == context_dir.to_string_lossy()));
        assert!(args.windows(2).any(|a| a[0] == "--add-dir" && a[1] == cfg.shared_dir.to_string_lossy()));
    }
    let skills_dir = cfg.shared_dir.join("dev_skills");
    fs::create_dir_all(&skills_dir).unwrap();
    fs::write(skills_dir.join("CATALOG.md"), "## Rust\n| `rust-pro` | Current skills |\n").unwrap();
    let catalog = cascade_server::workspace::catalog::load_skill_catalog(&cfg).unwrap();
    assert_eq!(catalog.len(), 1);
    assert_eq!(catalog[0].path, "dev_skills/rust-pro/SKILL.md");
    let router = build_router(AppState::new(cfg.clone(), Db::open(&base.root.join("data/cascade.db")).unwrap()));
    let (cookie, csrf, _) = setup_active_session(&router).await;
    // 1. Quota endpoint parses agy usage --json + codex rate_limits
    let (_, _, qbody) = send(&router, Request::get("/api/quota").header(header::COOKIE, &cookie).body(Body::empty()).unwrap()).await;
    assert_eq!(qbody["items"][0]["h5_used_pct"], 10.0);
    assert_eq!(qbody["items"][2]["h5_used_pct"], 12.5);
    // 2. Create thread -> agy 429 failovers safely to claude + streams SSE token/tool/usage/done
    let (_, _, thr) = send(&router, Request::post("/api/threads").header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &cookie).header("x-csrf-token", &csrf).body(Body::from(json!({ "title": "Test SSE", "workspace_id": "cascade", "execution_mode": "plan" }).to_string())).unwrap()).await;
    let tid = thr["id"].as_str().unwrap();
    let (mst, _, mres) = send(&router, Request::post(format!("/api/threads/{tid}/messages")).header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &cookie).header("x-csrf-token", &csrf).body(Body::from(json!({ "content": "Hi", "cli": "agy", "auto_failover": true }).to_string())).unwrap()).await;
    assert_eq!(mst, StatusCode::ACCEPTED);
    let rid = mres["run_id"].as_str().unwrap();
    let sse_resp = router.clone().oneshot(Request::get(format!("/api/threads/{tid}/stream?run_id={rid}")).header(header::COOKIE, &cookie).body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(sse_resp.status(), StatusCode::OK);
    let sse_txt = String::from_utf8_lossy(&sse_resp.into_body().collect().await.unwrap().to_bytes()).to_string();
    assert!(sse_txt.contains("event: failover") && sse_txt.contains("event: token") && sse_txt.contains("Hello ") && sse_txt.contains("Claude!") && sse_txt.contains("event: done"));
    let done: serde_json::Value = serde_json::from_str(sse_txt.split("event: done\n").nth(1).unwrap().lines().find_map(|l| l.strip_prefix("data: ")).unwrap()).unwrap();
    assert_eq!(done["turn_count"], 1);
    assert_eq!(done["rollover_turns"], 15);
    assert_eq!(done["context_guard"], "none");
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
    let nt = &rbody["new_thread"];
    assert_ne!(nt["id"], tid);
    assert_eq!(nt["title"], "Test SSE");
    assert_eq!(nt["parent_thread_id"], tid);
    assert_eq!(nt["checkpoint_summary"], rbody["summary_lines"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect::<Vec<_>>().join("\n"));
    for key in ["workspace_id", "workspace_path", "execution_mode", "agent_role", "skills", "preferred_cli", "preferred_tier"] {
        assert_eq!(nt[key], thr[key]);
    }
    let context = fs::read_to_string(context_dir.join("context.md")).unwrap();
    assert!(!context.contains("# Checkpoint") && context.contains("Hello Claude!"));
    let new_id = nt["id"].as_str().unwrap();
    let (_, _, detail) = send(&router, Request::get(format!("/api/threads/{new_id}")).header(header::COOKIE, &cookie).body(Body::empty()).unwrap()).await;
    assert_eq!(detail["thread"], *nt);
    assert!(detail["native_sessions"].as_array().unwrap().is_empty());
    let conn = rusqlite::Connection::open(&cfg.db_path).unwrap();
    assert!(cascade_server::db::cli_session_repo::list_cli_sessions(&conn, tid).unwrap().is_empty());
    let mut linked = cascade_server::db::thread_repo::get_thread(&conn, new_id).unwrap().unwrap();
    linked.skills = vec!["rust-pro".into()];
    let (prompt, _) = cascade_server::orchestrator::handshake::build_turn_prompt(&linked, &cfg, "agy", &[], &[], "Continue");
    assert!(prompt.contains("[Cascade Context]") && prompt.contains("dev_skills/rust-pro/SKILL.md"));
    assert!(prompt.contains("Hello Claude!") && prompt.contains(context_dir.join("context.md").to_str().unwrap()));
    assert!(prompt.contains(context_dir.join("checkpoint.md").to_str().unwrap()));
    let listed = cascade_server::db::thread_repo::list_threads(&conn, Default::default(), None, None, 100).unwrap();
    assert!(listed.iter().any(|t| t.id == new_id && t.parent_thread_id.as_deref() == Some(tid)));
    let (_, _, same) = send(&router, Request::post(format!("/api/threads/{new_id}/rollover")).header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &cookie).header("x-csrf-token", &csrf).body(Body::from(r#"{"create_new_thread":false}"#)).unwrap()).await;
    assert!(same["new_thread"].is_null());
    let (_, _, chained) = send(&router, Request::post(format!("/api/threads/{new_id}/rollover")).header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &cookie).header("x-csrf-token", &csrf).body(Body::from("{}")).unwrap()).await;
    assert_eq!(chained["new_thread"]["title"], "Test SSE");
    assert_eq!(chained["new_thread"]["parent_thread_id"], new_id);
}
