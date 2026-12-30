//! Skill tùy chỉnh: CRUD qua API, chặn slug lạ, tải từ host ngoài, đồng bộ `active-skills/` và cách ly lượt remote.

#[allow(dead_code)]
mod common;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use cascade_server::db::thread_repo::ThreadRow;
use cascade_server::orchestrator::handshake::build_turn_prompt;
use cascade_server::runner::{build_command, context_dirs, skill_dirs, RunSpec};
use serde_json::{json, Value};
use std::fs;

const MD: &str = "---\nname: Triển khai\ndescription: Đưa bản mới lên\nallowed-tools: Bash\n---\nLàm $ARGUMENTS\n";

struct Api { app: common::TestApp, cookie: String, csrf: String }

impl Api {
    async fn new() -> Self {
        let app = common::new_test_app();
        let (cookie, csrf, _) = common::setup_active_session(&app.router).await;
        Self { app, cookie, csrf }
    }
    async fn call(&self, method: Method, uri: &str, body: Value) -> (StatusCode, Value) {
        let req = Request::builder().method(method).uri(uri).header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &self.cookie).header("x-csrf-token", &self.csrf)
            .body(Body::from(if body.is_null() { String::new() } else { body.to_string() })).unwrap();
        let (st, _, body) = common::send(&self.app.router, req).await;
        (st, body)
    }
    async fn save(&self, body: Value) -> (StatusCode, Value) { self.call(Method::POST, "/api/skills", body).await }
}

fn thread(remote: bool) -> ThreadRow {
    ThreadRow {
        id: "t_skill".into(), title: "x".into(), workspace_id: Some("Cascade".into()), workspace_path: None,
        execution_mode: "auto".into(), agent_role: "dev".into(), skills: vec!["deploy-it".into()], preferred_cli: "claude".into(),
        preferred_tier: "balanced".into(), created_at: 0, updated_at: 0, parent_thread_id: None,
        checkpoint_summary: None, preferred_model: String::new(), preferred_effort: String::new(),
        worktree_branch: None, kanboard_task_id: None, kanboard_project_id: None, is_remote_run: remote, kind: "personal".into(), archived_at: None, pinned_at: None, workflow: "chat".into(),
    }
}

fn spec(api: &Api, cli: &str) -> RunSpec {
    RunSpec {
        thread_id: "t_skill".into(), workspace_id: Some("Cascade".into()), cli: cli.into(), model: String::new(),
        effort: String::new(), execution_mode: "edit".into(), cwd: api.app.root.clone(), attach_shared_dir: true,
        native_session_id: None, thread_title: "x".into(), prompt: "x".into(), ephemeral: false, bwrap_ready: true,
        dispatch_depth: 0, internal_token: "tok".into(), run_id: "r".into(), message_id: "m".into(), strict_read_only: false,
    }
}

#[tokio::test]
async fn crud_syncs_active_dirs_per_cli() {
    let api = Api::new().await;
    let data = api.app.config.data_dir.clone();
    let active = |cli: &str| data.join("active-skills").join(cli).join("deploy-it/SKILL.md");

    let (st, body) = api.save(json!({ "slug": "deploy-it", "content": MD, "create": true })).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let item = &body["items"][0];
    assert_eq!((body["index_hint"].as_bool(), item["name"].as_str()), (Some(false), Some("Triển khai")));
    assert_eq!(item["clis"], json!(["agy", "claude", "codex"]));
    assert_eq!((item["compat"]["valid"].as_bool(), &item["compat"]["warnings"]), (Some(true), &json!([])));
    assert_eq!(item["compat"]["claude_only"].as_array().unwrap().len(), 2);
    assert!(["agy", "claude", "codex"].iter().all(|c| active(c).is_file()));
    assert!(fs::read_to_string(data.join("active-skills/agy/INDEX.md")).unwrap().contains("`deploy-it` — Đưa bản mới lên"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for f in ["skills.json", "skills/deploy-it/SKILL.md"] {
            assert_eq!(fs::metadata(data.join(f)).unwrap().permissions().mode() & 0o777, 0o600, "{f}");
        }
    }
    assert_eq!(api.save(json!({ "slug": "deploy-it", "content": MD, "create": true })).await.0, StatusCode::CONFLICT);
    let (_, one) = api.call(Method::GET, "/api/skills/deploy-it", Value::Null).await;
    assert_eq!(one["content"], MD);

    let (st, body) = api.call(Method::PATCH, "/api/skills/deploy-it", json!({ "clis": ["claude"] })).await;
    assert_eq!((st, &body["items"][0]["clis"]), (StatusCode::OK, &json!(["claude"])));
    assert!(active("claude").is_file() && !data.join("active-skills/agy").exists() && !active("codex").exists());
    api.call(Method::PATCH, "/api/skills/deploy-it", json!({ "enabled": false })).await;
    assert!(!active("claude").exists());

    let (_, lib) = api.call(Method::GET, "/api/kit/library", Value::Null).await;
    assert!(lib["skills"].as_array().unwrap().iter().any(|s| s["slug"] == "deploy-it" && s["source"] == "custom"));
    assert!(lib["skills"].as_array().unwrap().iter().any(|s| s["slug"] == "rust-pro" && s["source"] == "system"));

    let (st, body) = api.call(Method::DELETE, "/api/skills/deploy-it", Value::Null).await;
    assert_eq!((st, body["items"].as_array().unwrap().len()), (StatusCode::OK, 0));
    assert!(!data.join("skills/deploy-it").exists());
    assert_eq!(api.call(Method::GET, "/api/skills/deploy-it", Value::Null).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn rejects_traversal_taken_slugs_and_foreign_hosts() {
    let api = Api::new().await;
    for slug in ["../etc", "a/b", "A-b", "x", "-ab", &"a".repeat(33)] {
        assert_eq!(api.save(json!({ "slug": slug, "content": MD })).await.0, StatusCode::BAD_REQUEST, "{slug}");
    }
    for slug in ["rust-pro", "compact", "settings", "fetch"] {
        assert_eq!(api.save(json!({ "slug": slug, "content": MD })).await.0, StatusCode::CONFLICT, "{slug}");
    }
    for uri in ["/api/skills/..%2F..%2Fcascade.db", "/api/skills/%2E%2E"] {
        assert_eq!(api.call(Method::GET, uri, Value::Null).await.0, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(api.call(Method::DELETE, uri, Value::Null).await.0, StatusCode::BAD_REQUEST, "{uri}");
    }
    for url in ["http://github.com/a/b", "https://evil.com/SKILL.md", "https://github.com.evil.com/a", "https://u@github.com/a",
        "https://github.com:8443/a", "https://evil.com\\@github.com/a", "file:///etc/passwd"] {
        assert_eq!(api.call(Method::POST, "/api/skills/fetch", json!({ "url": url })).await.0, StatusCode::BAD_REQUEST, "{url}");
    }
    use cascade_server::skills::fetch::{normalize, suggested_slug};
    let raw = "https://raw.githubusercontent.com/o/r/main/skills/my-skill/SKILL.md";
    assert_eq!(normalize("https://github.com/o/r/blob/main/skills/my-skill/SKILL.md").unwrap(), raw);
    assert_eq!(suggested_slug("", raw), "my-skill");
    assert_eq!(suggested_slug("Code Review", raw), "code-review");
}

#[tokio::test]
async fn enabled_skill_reaches_each_cli_but_never_remote_runs() {
    let api = Api::new().await;
    let cfg = api.app.config.clone();
    api.save(json!({ "slug": "deploy-it", "content": MD })).await;
    let prompt = |remote, cli: &str| build_turn_prompt(&thread(remote), &cfg, cli, &[], &[], "chạy /deploy-it").0;
    assert!(!prompt(false, "agy").contains("INDEX.md"), "mặc định tắt dòng INDEX.md");
    let (_, body) = api.call(Method::POST, "/api/skills/settings", json!({ "index_hint": true })).await;
    assert_eq!(body, json!({ "index_hint": true }));

    for cli in ["agy", "claude", "codex"] {
        let dir = cfg.data_dir.join("active-skills").join(cli);
        let local = prompt(false, cli);
        let file = dir.join("deploy-it/SKILL.md").display().to_string(); assert!(local.contains(&format!("deploy-it -> {file}")), "{local}");
        assert!(local.contains(&format!("(lazy-load nếu cần): {file}")), "{local}");
        assert_eq!(local.matches("INDEX.md").count(), 1);
        let remote = prompt(true, cli);
        assert!(!remote.contains("active-skills") && !remote.contains("[Slash Skills]"), "{remote}");
        let mut s = spec(&api, cli);
        assert_eq!(skill_dirs(&cfg, &s), vec![dir.display().to_string()]);
        assert!(!context_dirs(&cfg, &s).contains(&dir.display().to_string()));
        let args = build_command(&cfg, &s).unwrap().1;
        let listed = args.iter().any(|a| a.contains("active-skills"));
        assert_eq!(listed, cli != "codex", "codex không đưa kho skill vào writable_roots");
        s.restrict(true);
        assert!(skill_dirs(&cfg, &s).is_empty());
        match build_command(&cfg, &s) {
            Ok((_, args)) => assert!(cli != "agy" && !args.iter().any(|a| a.contains("active-skills"))),
            Err(e) => assert_eq!((cli, e.code()), ("agy", "conflict")), // lượt remote không chạy agy
        }
    }
}
