//! 0.46.1: vai mẫu, kế thừa `role_routes`, CRUD qua REST, `@vai` và quyền `verify`.
mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::orchestrator::settings::OrchestratorSettings;
use cascade_server::roles::{list, parse_leading_mention};
use cascade_server::runner::{agy, claude, codex, RunSpec};
use common::{new_test_app, send, setup_active_session, TestApp};
use serde_json::{json, Value};

async fn call(app: &TestApp, auth: &(String, String, Vec<u8>), method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    let req = Request::builder().method(method).uri(uri).header(header::COOKIE, &auth.0)
        .header("x-csrf-token", &auth.1).header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string())).unwrap();
    let (status, _, out) = send(&app.router, req).await;
    (status, out)
}

fn role<'a>(body: &'a Value, id: &str) -> Option<&'a Value> { body["items"].as_array().unwrap().iter().find(|r| r["id"] == id) }

#[tokio::test]
async fn builtin_roles_crud_override_reset_and_forget() {
    let app = new_test_app();
    let a = setup_active_session(&app.router).await;
    let (st, all) = call(&app, &a, "GET", "/api/roles", json!({})).await;
    assert_eq!((st, all["items"].as_array().unwrap().len(), &all["max_prompt_bytes"]), (StatusCode::OK, 12, &json!(4096)));
    for stage in ["plan", "dev", "qc", "deliver"] {
        assert!(all["items"].as_array().unwrap().iter().any(|r| r["stage"] == stage));
    }
    for r in all["items"].as_array().unwrap() {
        assert!((150..=400).contains(&r["prompt"].as_str().unwrap().len()), "{}", r["id"]);
    }
    // Vai chưa ghi đè kế thừa `role_routes` cũ.
    let qa = role(&all, "dev-qa-tester").unwrap();
    assert_eq!((&qa["cli"], &qa["permission"], &qa["source"]), (&json!("codex"), &json!("verify"), &json!("builtin")));

    let (st, saved) = call(&app, &a, "PUT", "/api/roles/dev-qa-tester", json!({ "cli": "claude" })).await;
    assert_eq!((st, &saved["source"], &saved["overridden"], &saved["name"]), (StatusCode::OK, &json!("global"), &json!(true), &json!("QA Tester")));
    let (_, saved) = call(&app, &a, "PUT", "/api/roles/dev-qa-tester?workspace_id=Cascade", json!({ "tier": "deep" })).await;
    assert_eq!((&saved["source"], &saved["cli"], &saved["tier"]), (&json!("project"), &json!("claude"), &json!("deep")));
    let (st, _) = call(&app, &a, "PUT", "/api/roles/my-writer", json!({ "name": "Viết", "aliases": ["w"] })).await;
    assert_eq!(st, StatusCode::OK);

    for (id, body) in [("my-writer", json!({ "prompt": "a".repeat(4097) })), ("X", json!({ "name": "x" })),
        ("no-name", json!({})), ("dev-ba", json!({ "permission": "root" })), ("dev-ba", json!({ "aliases": ["A B"] }))] {
        let (st, _) = call(&app, &a, "PUT", &format!("/api/roles/{id}"), body).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{id}");
    }
    let (st, _) = call(&app, &a, "PUT", "/api/roles/dev-ba?workspace_id=khong-co", json!({})).await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    cascade_server::roles::forget_workspace(&app.config, "Cascade");
    let (_, ws) = call(&app, &a, "GET", "/api/roles?workspace_id=cascade", json!({})).await;
    assert_eq!(role(&ws, "dev-qa-tester").unwrap()["source"], "global");
    let (_, out) = call(&app, &a, "DELETE", "/api/roles/my-writer", json!({})).await;
    assert!(out["ok"] == true && role(&out, "my-writer").is_none());
    let (_, out) = call(&app, &a, "POST", "/api/roles/reset", json!({})).await;
    assert_eq!(role(&out, "dev-qa-tester").unwrap()["source"], "builtin");
}

#[test]
fn leading_mention_matches_enabled_roles_only() {
    let app = new_test_app();
    let mut roles = list(&app.config, "", &OrchestratorSettings::default().role_routes);
    let hit = |t: &str, r: &[cascade_server::roles::RoleItem]| parse_leading_mention(t, r).map(|x| x.id.clone());
    assert_eq!(hit("@security soát giúp", &roles).as_deref(), Some("dev-security-reviewer"));
    assert_eq!(hit("  @QA, chạy test", &roles).as_deref(), Some("dev-qa-tester"));
    assert_eq!(hit("@dev-ux-ui\nvẽ", &roles).as_deref(), Some("dev-ux-ui"));
    for text in ["@src/app.ts sửa", "@qa.md", "hỏi @qa", "@ai-do", "@"] {
        assert_eq!(hit(text, &roles), None, "{text}");
    }
    roles.iter_mut().for_each(|r| r.def.enabled = false);
    assert_eq!(hit("@security", &roles), None);
}

#[test]
fn verify_mode_flags_on_three_clis() {
    let app = new_test_app();
    let spec = RunSpec {
        thread_id: "t".into(), workspace_id: None, cli: "claude".into(), model: String::new(), effort: String::new(),
        execution_mode: "verify".into(), cwd: app.root.clone(), attach_shared_dir: false, native_session_id: None,
        thread_title: "w".into(), prompt: "chạy test".into(), ephemeral: true, bwrap_ready: false, dispatch_depth: 1,
        internal_token: String::new(), run_id: String::new(), message_id: String::new(), strict_read_only: false,
    };
    let has = |args: &[String], pair: [&str; 2]| args.windows(2).any(|w| w == pair);
    let c = claude::build_args(&app.config, &spec);
    assert!(has(&c, ["--permission-mode", "auto"]) && has(&c, ["--disallowedTools", "Edit,Write,NotebookEdit"]));
    assert!(has(&codex::build_args(&app.config, &spec).unwrap(), ["--sandbox", "read-only"]));
    assert!(has(&agy::build_args(&app.config, &spec), ["--mode", "plan"]));
}
