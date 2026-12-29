//! Giàn thử bảng ngữ cảnh: chat `t` có đủ 3 CLI giả; claude giả ghi lại từng lần bị gọi.
#![allow(dead_code)]
use crate::common::{new_test_app, send, setup_active_session, TestApp};
use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use cascade_server::{api::build_router, db::{cli_session_repo as repo, usage_repo}, state::AppState};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::{fs, os::unix::fs::PermissionsExt, path::Path};

pub const TABLE: &str = "## Context Usage\n\n**Tokens:** 23.6k / 400k (6%)\n\n### Estimated usage by category\n\n| Category | Tokens | Percentage |\n|--|--|--|\n| System prompt | 3k | 0.8% |\n| Messages | 20.6k | 5% |\n| MCP tools (deferred) | 36.5k | 9.1% |\n| Free space | 343.4k | 85.8% |\n| Autocompact buffer | 33k | 8.3% |\n\n### Memory Files\n\n| Type | Path | Tokens |\n|--|--|--|\n| Project | CLAUDE.md | 1.3k |\n";

/// `sh` ghi tham số và tên tệp MCP rồi in `out.json` sau `wait` giây.
const FAKE: &str = r#"#!/bin/sh
echo run >> "$0.calls"
printf '%s\n' "$@" > "$0.args"
[ -f "$0.wait" ] && sleep "$(cat "$0.wait")"
cat "$0.out"
"#;

pub struct Rig { pub app: TestApp, pub st: AppState, router: Router, cookie: String, csrf: String }

pub async fn rig() -> Rig {
    let app = new_test_app();
    std::env::set_var("CASCADE_MCP_SCRIPT", concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/cascade_context_mcp.py"));
    let mut cfg = app.config.clone();
    for (cli, slot) in [("agy", &mut cfg.agy_bin), ("claude", &mut cfg.claude_bin), ("codex", &mut cfg.codex_bin)] {
        let bin = app.root.join(format!("{cli}-gia"));
        fs::write(&bin, FAKE).unwrap();
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
        *slot = bin.to_string_lossy().into_owned();
    }
    let cwd = app.root.join("Workspace/Cascade");
    fs::write(cwd.join("CLAUDE.md"), "@AGENTS.md\n").unwrap();
    fs::create_dir_all(cwd.join("memory")).unwrap();
    fs::write(cwd.join("memory/MEMORY.md"), "nhật ký").unwrap();
    let st = AppState::new(cfg, app.db.clone());
    let router = build_router(st.clone());
    let (cookie, csrf, _) = setup_active_session(&router).await;
    let r = Rig { app, st, router, cookie, csrf };
    r.output(&json!({ "type": "result", "is_error": false, "result": TABLE }).to_string());
    let path = cwd.to_string_lossy().into_owned();
    r.db(move |c| {
        c.execute("INSERT INTO threads (id,title,workspace_id,workspace_path,preferred_cli,created_at,updated_at) VALUES ('t','T','cascade',?1,'codex',1,1)", [path]).unwrap();
        for (cli, id, tokens) in [("claude", "c1", 90_000), ("codex", "x1", 50)] {
            repo::attach_cli_session(c, "t", cli, id, true, 1).unwrap();
            c.execute("UPDATE thread_cli_sessions SET ctx_tokens = ?2, turn_count = 7 WHERE cli = ?1", rusqlite::params![cli, tokens]).unwrap();
        }
    }).await;
    r
}

impl Rig {
    pub async fn db(&self, f: impl FnOnce(&Connection) + Send + 'static) { self.app.db.run(move |c| { f(c); Ok(()) }).await.unwrap(); }
    fn file(&self, cli: &str, ext: &str) -> std::path::PathBuf { self.app.root.join(format!("{cli}-gia.{ext}")) }
    pub fn output(&self, body: &str) { fs::write(self.file("claude", "out"), body).unwrap(); }
    pub fn wait(&self, secs: &str) { fs::write(self.file("claude", "wait"), secs).unwrap(); }
    pub fn calls(&self, cli: &str) -> usize { fs::read_to_string(self.file(cli, "calls")).unwrap_or_default().lines().count() }
    pub fn args(&self) -> String { fs::read_to_string(self.file("claude", "args")).unwrap() }

    pub async fn call(&self, method: Method, uri: &str, body: Value, csrf: bool) -> (StatusCode, Value) {
        let mut req = Request::builder().method(method).uri(uri).header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &self.cookie);
        if csrf { req = req.header("x-csrf-token", &self.csrf); }
        let (code, _, out) = send(&self.router, req.body(Body::from(body.to_string())).unwrap()).await;
        (code, out)
    }
    pub async fn detail(&self) -> Value {
        let (code, out) = self.call(Method::GET, "/api/threads/t/context-detail", Value::Null, false).await;
        assert_eq!(code, StatusCode::OK, "{out}");
        out
    }
    pub async fn measure(&self, force: bool) -> Value {
        let body = json!({ "cli": "claude", "force": force });
        let (code, out) = self.call(Method::POST, "/api/threads/t/context-detail/measure", body, true).await;
        assert_eq!(code, StatusCode::OK, "{out}");
        out
    }
}

/// Lượt gần nhất của `cli` chạy bằng `model`.
pub fn used_model(c: &Connection, cli: &str, model: &str) {
    let (_, mid, _) = cascade_server::db::run_repo::begin_turn(c, "t", "r", "hỏi", cli, 1).unwrap();
    cascade_server::db::run_repo::finish_assistant_message(c, &mid, cli, "đáp", "complete", 1).unwrap();
    usage_repo::record_usage_event(c, &usage_repo::UsageEventInput {
        cli, model, source: "stream", source_key: model, message_id: Some(&mid), observed_at: 1, input_tokens: 1, output_tokens: 1, cost_micro_usd: 0,
    }).unwrap();
}

pub fn card<'a>(detail: &'a Value, cli: &str) -> &'a Value {
    detail["clis"].as_array().unwrap().iter().find(|c| c["cli"] == cli).unwrap()
}

pub fn exists(path: &str) -> bool { Path::new(path).exists() }
