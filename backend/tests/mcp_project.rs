//! MCP theo dự án: kế thừa/bật/tắt, agy bỏ qua, cổng điều kiện giữ nguyên, cách ly remote, dọn ghi đè.

#[allow(dead_code)]
mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::mcp::{self, attach, custom, project};
use cascade_server::orchestrator::context_bridge::prepare_mcp_and_env;
use cascade_server::runner::RunSpec;
use serde_json::{json, Value};

fn has(c: &cascade_server::config::AppConfig, cli: &str, ws: Option<&str>, id: &str) -> bool {
    mcp::active_for_workspace(c, cli, ws).iter().any(|a| a.id == id)
}

fn add_custom(c: &cascade_server::config::AppConfig, enabled: bool) {
    let inp = json!({ "id": "koa", "kind": "http", "url": "https://koa.example/mcp", "enabled": enabled, "clis": ["claude", "codex", "agy"] });
    custom::upsert(c, serde_json::from_value(inp).unwrap()).unwrap();
}

#[test]
fn overrides_inherit_enable_disable_and_cleanup() {
    let app = common::new_test_app();
    let c = &app.config;
    add_custom(c, true);
    assert!(has(c, "claude", Some("cascade"), "koa") && !has(c, "claude", Some("cascade"), "memory"));
    project::set(c, "Cascade", "koa", Some(false)).unwrap();
    // Preset chưa từng lưu trong `servers` vẫn bật riêng được.
    project::set(c, "cascade", "memory", Some(true)).unwrap();
    project::set(c, "cascade", "github", Some(true)).unwrap();
    for cli in ["claude", "codex"] {
        assert!(!has(c, cli, Some("CASCADE"), "koa") && has(c, cli, Some("cascade"), "memory"));
        assert!(!has(c, cli, Some("cascade"), "github"), "thiếu khóa bắt buộc thì bật riêng cũng không gắn");
        assert!(has(c, cli, Some("homenas"), "koa") && has(c, cli, None, "koa"));
    }
    assert!(has(c, "agy", Some("cascade"), "koa") && !has(c, "agy", Some("cascade"), "memory"), "agy bỏ qua ghi đè");
    assert!(!attach::claude_servers_for(c, Some("cascade")).contains_key("koa"));
    assert!(project::set(c, "cascade", "mcp-stitch", Some(false)).is_err() && project::set(c, "cascade", "x", Some(true)).is_err());
    project::set(c, "cascade", "koa", None).unwrap();
    assert!(has(c, "claude", Some("cascade"), "koa"), "kế thừa lại");

    project::set(c, "cascade", "koa", Some(false)).unwrap();
    custom::delete(c, "koa").unwrap();
    add_custom(c, true);
    assert!(has(c, "claude", Some("cascade"), "koa"), "xóa MCP thì ghi đè cũ mất theo");
    project::forget_workspace(c, "CASCADE");
    assert!(mcp::load(c).projects.is_empty());
}

#[test]
fn run_uses_workspace_override_but_remote_gets_nothing() {
    let app = common::new_test_app();
    let c = &app.config;
    let script = app.root.join("ctx.py");
    std::fs::write(&script, "").unwrap();
    std::env::set_var("CASCADE_MCP_SCRIPT", &script);
    project::set(c, "cascade", "memory", Some(true)).unwrap();
    for (cli, remote) in [("claude", false), ("codex", false), ("claude", true), ("codex", true)] {
        let mut spec = RunSpec {
            thread_id: format!("t_mcpws_{cli}_{remote}"), workspace_id: Some("cascade".into()), cli: cli.into(),
            model: String::new(), effort: String::new(), execution_mode: "auto".into(), cwd: app.root.clone(),
            attach_shared_dir: true, native_session_id: None, thread_title: "x".into(), prompt: "x".into(), ephemeral: false,
            bwrap_ready: false, dispatch_depth: 0, internal_token: "tok".into(), run_id: "r".into(), message_id: "m".into(),
            strict_read_only: false,
        };
        if remote { spec.restrict(true); }
        let (mut cmd, mut args) = (tokio::process::Command::new("true"), Vec::new());
        let _guard = prepare_mcp_and_env(c, &spec, &mut cmd, &mut args);
        if remote {
            assert!(args.is_empty(), "lượt remote không có MCP dù đã bật riêng");
        } else if cli == "claude" {
            assert!(std::fs::read_to_string(&args[1]).unwrap().contains("server-memory"));
        } else {
            assert!(args.iter().any(|a| a.starts_with("mcp_servers.memory.command=")), "{args:?}");
        }
    }
}

#[tokio::test]
async fn http_api_lists_changes_and_forgets_deleted_project() {
    let app = common::new_test_app();
    let (cookie, csrf, _) = common::setup_active_session(&app.router).await;
    let call = |method: &str, uri: &str, body: Value| {
        let req = Request::builder().method(method).uri(uri).header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &cookie).header("x-csrf-token", &csrf).body(Body::from(body.to_string())).unwrap();
        common::send(&app.router, req)
    };
    let (st, _, out) = call("PUT", "/api/mcp/projects/CASCADE/memory", json!({ "mode": "enable" })).await;
    assert_eq!((st, out["workspace_id"].as_str()), (StatusCode::OK, Some("cascade")), "{out}");
    let (_, _, out) = call("GET", "/api/mcp/projects/cascade", json!({})).await;
    let find = |id: &str| out["items"].as_array().unwrap().iter().find(|i| i["id"] == id).unwrap().clone();
    let m = find("memory");
    assert_eq!((&m["override"], &m["global_enabled"], &m["effective_claude"], &m["effective_codex"]),
        (&json!(true), &json!(false), &json!(true), &json!(true)), "{m}");
    assert!(find("context7")["override"].is_null() && find("cascade_context")["locked"] == true && find("mcp-stitch")["locked"] == true);
    assert!(out["agy_note"].as_str().unwrap().contains("agy"));
    let locked = call("PUT", "/api/mcp/projects/cascade/cascade_context", json!({ "mode": "disable" })).await.0;
    assert_eq!(locked, StatusCode::BAD_REQUEST);
    assert_eq!(call("GET", "/api/mcp/projects/khong-co", json!({})).await.0, StatusCode::NOT_FOUND);
    let (st, _, out) = call("DELETE", "/api/workspaces/cascade", json!({})).await;
    assert_eq!(st, StatusCode::OK, "{out}");
    assert!(mcp::load(&app.config).projects.is_empty());
}
