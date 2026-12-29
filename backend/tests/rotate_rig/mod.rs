//! Giàn thử làm mới phiên: claude giả trả đúng mã khi nối phiên cũ, trả mã mới khi mở phiên mới.
#![allow(dead_code)]
use crate::common::{new_test_app, send, setup_active_session, TestApp};
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::db::{cli_session_repo as repo, run_repo};
use cascade_server::{api::build_router, config::AppConfig, state::AppState};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::{fs, os::unix::fs::PermissionsExt, time::Duration};

/// Có tệp `limit` thì báo 429 trước khi có mã phiên.
const FAKE: &str = r#"#!/bin/sh
[ "$1" = "-p" ] || exit 0
[ "$2" = "--no-session-persistence" ] && exit 1 # lệnh dò quota
printf '%s' "$2" > "$0.prompt"
if [ -f "$0.limit" ]; then rm "$0.limit"; echo 'HTTP 429 rate_limit exceeded' >&2; exit 1; fi
id=cl-moi
case "$*" in *"-r cl-cu"*) id=cl-cu;; esac
echo '{"type":"system","subtype":"init","session_id":"'$id'"}'
echo '{"type":"stream_event","event":{"delta":{"text":"DAP-MOI"}}}'
"#;

pub struct Rig { pub app: TestApp, pub cfg: AppConfig, router: Router, token: String, cookie: String, csrf: String }

/// Chat `t` (dự án `ws`, vai trò `dev-backend`) đã xong 6 lượt trên phiên `cl-cu` với `tokens` token.
pub async fn rig(tokens: i64) -> Rig {
    let app = new_test_app();
    let bin = app.root.join("claude-gia");
    fs::write(&bin, FAKE).unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    let cfg = AppConfig { claude_bin: bin.to_string_lossy().into_owned(), ..app.config.clone() };
    let st = AppState::new(cfg.clone(), app.db.clone());
    let (token, router) = (st.internal_token.clone(), build_router(st));
    let (cookie, csrf, _) = setup_active_session(&router).await;
    app.db.run(move |c| {
        c.execute("INSERT INTO threads (id,title,workspace_id,agent_role,created_at,updated_at) VALUES ('t','T','ws','dev-backend',1,1)", []).unwrap();
        for n in 1..=6 { turn(c, &format!("HOI-{n}"), &format!("DAP-{n}"), "complete"); }
        repo::attach_cli_session(c, "t", "claude", "cl-cu", true, cascade_server::auth::unix_now())?;
        c.execute("UPDATE thread_cli_sessions SET turn_count = 6, est_bytes = 999, last_message_seq = 12, ctx_hash = 'h', ctx_turn = 6, ctx_tokens = ?1", [tokens]).unwrap();
        Ok(())
    }).await.unwrap();
    Rig { app, cfg, router, token, cookie, csrf }
}

pub fn turn(c: &Connection, ask: &str, reply: &str, status: &str) -> i64 {
    let (seq, mid, _) = run_repo::begin_turn(c, "t", "r", ask, "claude", 1).unwrap();
    run_repo::finish_assistant_message(c, &mid, "claude", reply, status, 1).unwrap();
    seq
}

impl Rig {
    async fn call(&self, req: axum::http::request::Builder, body: Value) -> (StatusCode, Value) {
        let req = req.header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &self.cookie)
            .header("x-csrf-token", &self.csrf).header("x-internal-token", &self.token).body(Body::from(body.to_string())).unwrap();
        let (code, _, out) = send(&self.router, req).await;
        (code, out)
    }
    pub async fn post(&self, uri: &str, body: Value) -> (StatusCode, Value) { self.call(Request::post(uri), body).await }

    /// Gửi một tin, đợi lượt xong, trả prompt CLI nhận được.
    pub async fn say(&self, text: &str) -> String {
        let (code, out) = self.post("/api/threads/t/messages", json!({ "content": text, "cli": "claude", "auto_failover": false })).await;
        assert_eq!(code, StatusCode::ACCEPTED, "{out}");
        for _ in 0..200 {
            tokio::time::sleep(Duration::from_millis(25)).await;
            if !self.app.db.run(|c| repo::has_active_run(c, "t")).await.unwrap() { break; }
        }
        self.prompt()
    }
    pub fn limit_once(&self) { fs::write(self.app.root.join("claude-gia.limit"), "").unwrap(); }
    pub fn prompt(&self) -> String { fs::read_to_string(self.app.root.join("claude-gia.prompt")).unwrap() }
    pub async fn session(&self) -> repo::CliSessionRow {
        self.app.db.run(|c| Ok(repo::list_cli_sessions(c, "t")?.remove(0))).await.unwrap()
    }
    pub async fn segments(&self) -> Vec<Value> {
        let (code, out) = self.call(Request::get("/api/threads/t/messages?limit=2"), Value::Null).await;
        assert_eq!(code, StatusCode::OK, "{out}");
        out["segments"].as_array().unwrap().clone()
    }
}
