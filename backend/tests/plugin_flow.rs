//! API plugin qua router thật: bản xem trước dựng sẵn (không cần mạng), slug, đồng bộ skill, cách ly remote.

#[allow(dead_code)]
mod common;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use cascade_server::auth::unix_now;
use cascade_server::runner::{skill_dirs, RunSpec};
use cascade_server::skills::{active, store};
use serde_json::{json, Value};
use std::fs;

struct Api { app: common::TestApp, cookie: String, csrf: String }

impl Api {
    async fn call(&self, method: Method, uri: &str, body: Value) -> (StatusCode, Value) {
        let req = Request::builder().method(method).uri(uri).header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &self.cookie).header("x-csrf-token", &self.csrf)
            .body(Body::from(if body.is_null() { String::new() } else { body.to_string() })).unwrap();
        let (st, _, body) = common::send(&self.app.router, req).await;
        (st, body)
    }
    /// Dựng bản xem trước như `staging::create` để lại.
    fn stage(&self, id: &str, skills: &[&str]) -> String {
        let dir = self.app.config.data_dir.join("plugins/.staging").join(id);
        let files: Vec<Value> = skills.iter().map(|s| {
            let path = format!("skills/{s}/SKILL.md");
            fs::create_dir_all(dir.join("tree").join(&path).parent().unwrap()).unwrap();
            fs::write(dir.join("tree").join(&path), format!("---\nname: {s}\ndescription: mo ta {s}\n---\n")).unwrap();
            json!({ "path": path, "oid": s })
        }).collect();
        let meta = json!({ "url": "https://github.com/o/demo", "sha": "c".repeat(40), "created_at": unix_now(),
            "plugin_id": "o-demo", "repo": "demo", "files": files, "symlinks": [] });
        fs::write(dir.join("staging.json"), meta.to_string()).unwrap();
        id.to_string()
    }
}

#[tokio::test]
async fn install_resolves_slug_clashes_syncs_reads_and_removes() {
    let app = common::new_test_app();
    let (cookie, csrf, _) = common::setup_active_session(&app.router).await;
    let api = Api { app, cookie, csrf };
    let cfg = api.app.config.clone();
    let sid = api.stage(&"a".repeat(32), &["rust-pro", "helper"]);
    let (st, body) = api.call(Method::POST, "/api/plugins/install", json!({ "staging_id": sid })).await;
    assert_eq!(st, StatusCode::CONFLICT, "{body}");
    assert!(body["error"]["message"].as_str().unwrap().contains("o-demo-rust-pro"));
    let (st, body) = api.call(Method::POST, "/api/plugins/install",
        json!({ "staging_id": sid, "slugs": { "rust-pro": "o-demo-rust-pro" } })).await;
    assert_eq!((st, body["plugins"][0]["id"].as_str()), (StatusCode::OK, Some("o-demo")), "{body}");
    let index = fs::read_to_string(active::index(&cfg, "agy")).unwrap();
    assert!(index.contains("`helper` (plugin:o-demo)"), "{index}");
    assert!(active::has_enabled(&cfg, "codex") && active::file(&cfg, "claude", "o-demo-rust-pro").is_file());

    // Sửa Custom Skill không làm mất skill plugin.
    api.call(Method::POST, "/api/skills", json!({ "slug": "mine", "content": "---\nname: m\ndescription: d\n---\n" })).await;
    api.call(Method::DELETE, "/api/skills/mine", Value::Null).await;
    assert!(active::file(&cfg, "claude", "helper").is_file());
    let (_, one) = api.call(Method::GET, "/api/plugins/o-demo/skills/helper", Value::Null).await;
    assert!(one["content"].as_str().unwrap().contains("mo ta helper"), "{one}");
    let (_, lib) = api.call(Method::GET, "/api/kit/library", Value::Null).await;
    assert!(lib["skills"].as_array().unwrap().iter().any(|s| s["source"] == "plugin" && s["plugin_id"] == "o-demo"));

    let mut spec = RunSpec {
        thread_id: "t".into(), workspace_id: None, cli: "claude".into(), model: String::new(), effort: String::new(),
        execution_mode: "edit".into(), cwd: api.app.root.clone(), attach_shared_dir: true, native_session_id: None,
        thread_title: "x".into(), prompt: "x".into(), ephemeral: false, bwrap_ready: true, dispatch_depth: 0,
        internal_token: "tok".into(), run_id: "r".into(), message_id: "m".into(), strict_read_only: false,
    };
    assert_eq!(skill_dirs(&cfg, &spec).len(), 1);
    spec.restrict(true);
    assert!(skill_dirs(&cfg, &spec).is_empty());

    let (st, _) = api.call(Method::PATCH, "/api/plugins/o-demo", json!({ "clis": ["claude"] })).await;
    assert!(st == StatusCode::OK && !active::has_enabled(&cfg, "agy") && !active::dir(&cfg, "agy").exists());
    api.call(Method::PATCH, "/api/plugins/o-demo", json!({ "enabled": false })).await;
    assert!(!active::has_enabled(&cfg, "claude"));
    let (st, body) = api.call(Method::DELETE, "/api/plugins/o-demo", Value::Null).await;
    assert_eq!((st, &body["plugins"]), (StatusCode::OK, &json!([])));
    assert!(!cfg.data_dir.join("plugins/o-demo").exists());
}

#[tokio::test]
async fn rejects_bad_requests_and_keeps_corrupt_index() {
    let app = common::new_test_app();
    let (cookie, csrf, _) = common::setup_active_session(&app.router).await;
    let api = Api { app, cookie, csrf };
    let (st, _) = api.call(Method::POST, "/api/plugins/preview", json!({ "url": "file:///etc" })).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = api.call(Method::POST, "/api/plugins/install", json!({ "staging_id": "../../x" })).await;
    assert_eq!(st, StatusCode::GONE);
    let sid = api.stage(&"b".repeat(32), &["helper"]);
    let index = api.app.config.data_dir.join("plugins.json");
    fs::write(&index, "{hong").unwrap();
    let (st, _) = api.call(Method::POST, "/api/plugins/install", json!({ "staging_id": sid })).await;
    assert_eq!((st, fs::read_to_string(&index).unwrap().as_str()), (StatusCode::CONFLICT, "{hong"));
    assert!(store::load(&api.app.config).skills.is_empty());
}
