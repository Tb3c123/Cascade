//! Nén tại chỗ: chạy đúng phiên, giữ mã phiên, khóa thread khi đang nén, từ chối CLI không hỗ trợ.
#![cfg(unix)]
mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::db::{cli_session_repo as repo, run_repo};
use cascade_server::{api::build_router, state::AppState};
use common::{new_test_app, send, setup_active_session, TestApp};
use serde_json::{json, Value};
use std::{fs, os::unix::fs::PermissionsExt, time::Duration};

struct Ctx { app: TestApp, router: Router, cookie: String, csrf: String }

impl Ctx {
    async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        let req = Request::post(format!("/api/threads/t/{path}")).header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &self.cookie).header("x-csrf-token", &self.csrf).body(Body::from(body.to_string())).unwrap();
        let (code, _, out) = send(&self.router, req).await;
        (code, out)
    }

    async fn row(&self) -> (String, Option<i64>, i64) {
        self.app.db.run(|c| Ok(repo::list_cli_sessions(c, "t")?.remove(0))).await.map(|s| (s.native_id, s.ctx_tokens, s.turn_count)).unwrap()
    }
}

/// `claude` giả: ghi lại tham số rồi in `lines` như bản thật.
async fn setup(lines: &str, wait: &str) -> Ctx {
    let app = new_test_app();
    let bin = app.root.join("fake-claude");
    fs::write(app.root.join("out.jsonl"), lines).unwrap();
    let root = app.root.display();
    fs::write(&bin, format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > {root}/args\nsleep {wait}\ncat {root}/out.jsonl\n")).unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    let mut cfg = app.config.clone();
    cfg.claude_bin = bin.to_string_lossy().into_owned();
    let router = build_router(AppState::new(cfg, app.db.clone()));
    let (cookie, csrf, _) = setup_active_session(&router).await;
    app.db.run(|c| {
        c.execute("INSERT INTO threads (id,title,created_at,updated_at) VALUES ('t','T',0,0)", []).unwrap();
        repo::attach_cli_session(c, "t", "claude", "n1", true, 1)?;
        c.execute("UPDATE thread_cli_sessions SET ctx_tokens = 332000, turn_count = 7", []).unwrap();
        Ok(())
    }).await.unwrap();
    Ctx { app, router, cookie, csrf }
}

fn boundary(session: &str) -> String {
    json!({"type": "system", "subtype": "compact_boundary", "session_id": session, "compact_metadata": {"pre_tokens": 332000, "post_tokens": 6622}}).to_string()
}

#[tokio::test]
async fn compacts_the_same_native_session() {
    let ctx = setup(&boundary("n1"), "0").await;
    let (code, body) = ctx.post("compact", json!({ "cli": "claude" })).await;
    assert_eq!(code, StatusCode::OK, "{body}");
    assert_eq!((&body["cli"], &body["compacted"], &body["ctx_tokens"]), (&json!("claude"), &json!(true), &json!(6622)));
    assert_eq!(body["message"], "Đã nén ngữ cảnh claude: 332k → 7k token.");
    assert_eq!(ctx.row().await, ("n1".into(), Some(6622), 7));
    let args = fs::read_to_string(ctx.app.root.join("args")).unwrap();
    assert!(args.starts_with("-p\n/compact\n") && args.contains("\n-r\nn1\n"), "{args}");
}

#[tokio::test]
async fn failure_is_reported_and_keeps_the_old_size() {
    let short = json!({"type": "system", "subtype": "status", "compact_result": "failed", "compact_error": "Not enough messages to compact."});
    for (lines, want) in [(short.to_string(), StatusCode::BAD_REQUEST), (boundary("khác"), StatusCode::CONFLICT), (String::new(), StatusCode::CONFLICT)] {
        let ctx = setup(&lines, "0").await;
        let (code, body) = ctx.post("compact", json!({ "cli": "claude" })).await;
        assert_eq!(code, want, "{body}");
        assert_eq!(ctx.row().await, ("n1".into(), Some(332_000), 7));
    }
}

#[tokio::test]
async fn unsupported_or_missing_sessions_get_a_reason() {
    let ctx = setup("", "0").await;
    for (cli, why) in [("agy", "agy chưa có cờ nén ngữ cảnh headless"), ("codex", "tin nhắn thường"), ("xyz", "không hợp lệ")] {
        let (code, body) = ctx.post("compact", json!({ "cli": cli })).await;
        assert_eq!(code, StatusCode::BAD_REQUEST);
        assert!(body["error"]["message"].as_str().unwrap().contains(why), "{body}");
    }
    ctx.app.db.run(|c| { c.execute("DELETE FROM thread_cli_sessions", []).unwrap(); Ok(()) }).await.unwrap();
    assert_eq!(ctx.post("compact", json!({ "cli": "claude" })).await.0, StatusCode::BAD_REQUEST);
    assert!(!ctx.app.root.join("args").exists(), "không được gọi CLI");
}

#[tokio::test]
async fn compact_never_overlaps_other_work() {
    let ctx = setup(&boundary("n1"), "2").await;
    let (first, other) = tokio::join!(ctx.post("compact", json!({ "cli": "claude" })), async {
        tokio::time::sleep(Duration::from_millis(700)).await;
        (ctx.post("compact", json!({ "cli": "claude" })).await.0, ctx.post("rollover", json!({ "zero_cost": true })).await.0)
    });
    assert_eq!((first.0, other), (StatusCode::OK, (StatusCode::CONFLICT, StatusCode::CONFLICT)));
    ctx.app.db.run(|c| run_repo::begin_turn(c, "t", "r", "hỏi", "claude", 1).map(|_| ())).await.unwrap();
    assert_eq!(ctx.post("compact", json!({ "cli": "claude" })).await.0, StatusCode::CONFLICT);
}
