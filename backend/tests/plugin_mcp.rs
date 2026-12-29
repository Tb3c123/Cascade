//! MCP của plugin: duyệt theo hash kèm SHA, giá trị `${VAR}` mã hóa, gắn claude/codex, cách ly remote.

#[allow(dead_code)]
mod common;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use cascade_server::auth::unix_now;
use cascade_server::config::AppConfig;
use cascade_server::mcp::{self, attach};
use cascade_server::orchestrator::context_bridge::prepare_mcp_and_env;
use cascade_server::runner::RunSpec;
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
    /// Bản xem trước dựng sẵn gồm `.mcp.json` và `server.js`.
    fn stage(&self, nonce: &str, sha: &str, script: &str) -> String {
        let dir = self.app.config.data_dir.join("plugins/.staging").join(nonce);
        let def = json!({ "mcpServers": {
            "local": { "command": "node", "args": ["${CLAUDE_PLUGIN_ROOT}/server.js", "{data_dir}"],
                "env": { "API_KEY": "${API_KEY}", "MODE": "fast", "NODE_OPTIONS": "${API_KEY}" } },
            "web": { "url": "https://web.example/mcp", "headers": { "X-Fixed": "f", "Authorization": "Bearer ${WEB_KEY}" } },
            "bad": { "command": "npx", "args": ["-y", "@a/pkg", "${HOME}"] } } });
        fs::create_dir_all(dir.join("tree")).unwrap();
        fs::write(dir.join("tree/.mcp.json"), def.to_string()).unwrap();
        fs::write(dir.join("tree/server.js"), script).unwrap();
        let meta = json!({ "url": "https://github.com/o/demo", "sha": sha.repeat(40), "created_at": unix_now(),
            "plugin_id": "o-demo", "repo": "demo", "symlinks": [],
            "files": [{ "path": ".mcp.json", "oid": "a" }, { "path": "server.js", "oid": script }] });
        fs::write(dir.join("staging.json"), meta.to_string()).unwrap();
        nonce.to_string()
    }
    async fn state(&self, name: &str) -> Value {
        let (_, body) = self.call(Method::GET, "/api/plugins", Value::Null).await;
        body["plugins"][0]["mcp_states"].as_array().unwrap().iter().find(|s| s["name"] == name).unwrap().clone()
    }
}

fn codex(c: &AppConfig) -> (String, Vec<(String, String)>) {
    let mut cmd = tokio::process::Command::new("true");
    let out = attach::codex_overrides(c, &mut cmd).join("\n");
    let envs = cmd.as_std().get_envs().filter_map(|(k, v)| Some((k.to_str()?.into(), v?.to_str()?.into()))).collect();
    (out, envs)
}

#[tokio::test]
async fn approval_is_bound_to_hash_and_secrets_stay_private() {
    let app = common::new_test_app();
    let (cookie, csrf, _) = common::setup_active_session(&app.router).await;
    let api = Api { app, cookie, csrf };
    let c = api.app.config.clone();
    let sid = api.stage(&"a".repeat(32), "c", "v1");
    let (st, body) = api.call(Method::POST, "/api/plugins/install", json!({ "staging_id": sid })).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let local = api.state("local").await;
    let hash = local["current_hash"].as_str().unwrap().to_string();
    assert_eq!((&local["required_inputs"], &local["enabled"]), (&json!(["API_KEY"]), &json!(false)));
    let bad = api.state("bad").await;
    assert_eq!((&bad["supported"], &bad["unpinned_npx"]), (&json!(false), &json!(true)), "{bad}");

    let url = "/api/plugins/o-demo/mcp/local";
    let test = format!("{url}/test");
    assert_eq!(api.call(Method::POST, &test, Value::Null).await.0, StatusCode::CONFLICT);
    let req = |clis: Value, hash: &str, key: &str| json!({ "enabled": true, "clis": clis, "approve_hash": hash, "inputs": { "API_KEY": key } });
    let (st, body) = api.call(Method::POST, url, req(json!(["agy"]), &hash, "secret-value")).await;
    assert!(st == StatusCode::BAD_REQUEST && body.to_string().contains("agy"), "{body}");
    assert_eq!(api.call(Method::POST, url, req(json!(["codex"]), "old", "secret-value")).await.0, StatusCode::CONFLICT);
    let (st, body) = api.call(Method::POST, url, req(json!(["claude", "codex"]), &hash, "secret-value")).await;
    assert!(st == StatusCode::OK && !body.to_string().contains("secret-value"), "{body}");
    // "•••" giữ giá trị cũ.
    assert_eq!(api.call(Method::POST, url, req(json!(["claude", "codex"]), &hash, "•••")).await.0, StatusCode::OK);
    let raw = fs::read_to_string(c.data_dir.join("plugins.json")).unwrap();
    assert!(raw.contains("enc:v1:") && !raw.contains("secret-value"));

    let claude = Value::Object(attach::claude_servers(&c)).to_string();
    assert!(claude.contains("secret-value") && claude.contains(&format!("{}/server.js", "c".repeat(40))), "{claude}");
    assert!(claude.contains("{data_dir}") && !claude.contains("${"), "{claude}");
    let (out, envs) = codex(&c);
    assert_eq!(envs, vec![("API_KEY".to_string(), "secret-value".to_string())]);
    assert!(out.contains(".env={\"MODE\"=\"fast\"}") && out.contains(".env_vars=[\"API_KEY\"]"), "{out}");
    assert!(!out.contains("secret-value"), "{out}");
    assert!(mcp::active(&c, "agy").is_empty());

    for cli in ["claude", "codex"] {
        let mut spec = RunSpec {
            thread_id: format!("t_plg_{cli}"), workspace_id: None, cli: cli.into(), model: String::new(), effort: String::new(),
            execution_mode: "auto".into(), cwd: api.app.root.clone(), attach_shared_dir: true, native_session_id: None,
            thread_title: "x".into(), prompt: "x".into(), ephemeral: false, bwrap_ready: false, dispatch_depth: 0,
            internal_token: "tok".into(), run_id: "r".into(), message_id: "m".into(), strict_read_only: false,
        };
        spec.restrict(true);
        let (mut cmd, mut args) = (tokio::process::Command::new("true"), Vec::new());
        let _guard = prepare_mcp_and_env(&c, &spec, &mut cmd, &mut args);
        assert!(args.is_empty() && !cmd.as_std().get_envs().any(|(k, v)| k == "API_KEY" && v.is_some()));
    }

    let web = api.state("web").await;
    let body = json!({ "enabled": true, "clis": ["codex"], "approve_hash": web["current_hash"], "inputs": { "WEB_KEY": "web-secret" } });
    assert_eq!(api.call(Method::POST, "/api/plugins/o-demo/mcp/web", body).await.0, StatusCode::OK);
    let (out, envs) = codex(&c);
    assert!(out.contains(".http_headers={\"X-Fixed\"=\"f\"}") && out.contains(".env_http_headers={\"Authorization\"="), "{out}");
    assert!(!out.contains("web-secret") && envs.iter().any(|(_, v)| v == "Bearer web-secret"), "{out}");

    let (_, list) = api.call(Method::GET, "/api/mcp", Value::Null).await;
    let row = list["plugin_mcp"].as_array().unwrap().iter().find(|r| r["name"] == "local").unwrap();
    assert!(row["enabled"] == true && row["plugin_id"] == "o-demo" && row["id"].as_str().unwrap().starts_with("plg-local-"), "{row}");

    // Cập nhật đổi server.js: SHA mới, hash mới, tự tắt. MCP không trỏ vào tệp plugin giữ nguyên.
    let sid = api.stage(&"b".repeat(32), "d", "v2");
    let (st, body) = api.call(Method::POST, "/api/plugins/o-demo/update", json!({ "staging_id": sid })).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let now = api.state("local").await;
    assert!(now["current_hash"] != hash.as_str() && now["enabled"] == false && now["needs_reapprove"] == true, "{now}");
    assert_eq!(api.state("web").await["enabled"], true);
    assert_eq!(mcp::active(&c, "claude").len(), 0);
    assert_eq!(mcp::active(&c, "codex").len(), 1);
    assert_eq!(api.call(Method::POST, &test, Value::Null).await.0, StatusCode::CONFLICT);
}
