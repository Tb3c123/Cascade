//! `seq` thật của lượt gửi, trang lùi `before_seq` và đính kèm theo trang trên chat dài hơn 40 tin.
mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::{api::build_router, config::AppConfig, db::cli_session_repo, state::AppState};
use common::{new_test_app, send, setup_active_session, TestApp};
use rusqlite::params;
use serde_json::{json, Value};
use std::{fs, os::unix::fs::PermissionsExt, time::Duration};

struct Chat { app: TestApp, router: Router, cookie: String, csrf: String, tid: String }

impl Chat {
    async fn call(&self, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
        let req = Request::builder().method(method).uri(uri).header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &self.cookie).header("x-csrf-token", &self.csrf).body(Body::from(body.to_string())).unwrap();
        let (code, _, body) = send(&self.router, req).await;
        (code, body)
    }

    async fn page(&self, query: &str) -> Value {
        let (code, body) = self.call("GET", &format!("/api/threads/{}/messages{query}", self.tid), Value::Null).await;
        assert_eq!(code, StatusCode::OK, "{body}");
        body
    }

    async fn idle(&self) {
        for _ in 0..200 {
            tokio::time::sleep(Duration::from_millis(25)).await;
            let tid = self.tid.clone();
            if !self.app.db.run(move |c| cli_session_repo::has_active_run(c, &tid)).await.unwrap() { break; }
        }
    }
}

/// Chat có sẵn 60 tin, mỗi tin người dùng ở seq 1 và 59 kèm một tệp; CLI giả trả lời ngay.
async fn long_chat() -> Chat {
    let app = new_test_app();
    let bin = app.root.join("claude-fake");
    fs::write(&bin, "#!/bin/sh\n[ \"$1\" = \"-p\" ] || exit 0\necho '{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"cl-1\"}'\n\
        echo '{\"type\":\"stream_event\",\"event\":{\"delta\":{\"text\":\"OK\"}}}'\n").unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    let cfg = AppConfig { claude_bin: bin.to_string_lossy().into_owned(), ..app.config.clone() };
    let router = build_router(AppState::new(cfg, app.db.clone()));
    let (cookie, csrf, _) = setup_active_session(&router).await;
    let mut c = Chat { app, router, cookie, csrf, tid: String::new() };
    c.tid = c.call("POST", "/api/threads", json!({ "title": "Dài" })).await.1["id"].as_str().unwrap().into();
    let tid = c.tid.clone();
    c.app.db.run(move |conn| {
        for seq in 1..=60_i64 {
            let role = if seq % 2 == 1 { "user" } else { "assistant" };
            conn.execute("INSERT INTO messages (id, thread_id, seq, run_id, role, cli, content, status, created_at)
                 VALUES (?1, ?2, ?3, 'run_0', ?4, 'claude', 'cũ', 'complete', 1)",
                params![format!("msg_{seq}"), tid, seq, role]).unwrap();
        }
        for seq in [1_i64, 59] {
            conn.execute("INSERT INTO attachments (id, thread_id, message_seq, storage_key, filename, media_type, size_bytes, created_at)
                 VALUES (?1, ?2, ?3, ?1, 'a.txt', 'text/plain', 1, 1)", params![format!("att_{seq}"), tid, seq]).unwrap();
        }
        Ok(())
    }).await.unwrap();
    c
}

#[tokio::test]
async fn real_seq_backward_paging_and_revert_hit_the_right_message() {
    let c = long_chat().await;
    let latest = c.page("?limit=40").await;
    assert_eq!((latest["items"][0]["seq"].as_i64(), latest["has_older"].as_bool(), latest["total_count"].as_i64()), (Some(21), Some(true), Some(60)));
    assert!(latest["attachments"]["59"].is_array() && latest["attachments"].get("1").is_none(), "{latest}");

    let older = c.page("?before_seq=21").await;
    let items = older["items"].as_array().unwrap();
    assert_eq!((items.len(), items[0]["seq"].as_i64(), items[19]["seq"].as_i64()), (20, Some(1), Some(20)));
    assert_eq!((older["has_older"].as_bool(), older["next_cursor"].is_null()), (Some(false), true));
    assert!(older["attachments"]["1"].is_array() && older["attachments"].get("59").is_none(), "{older}");
    let small = c.page("?before_seq=21&limit=5").await;
    assert_eq!((small["items"][0]["seq"].as_i64(), small["has_older"].as_bool()), (Some(16), Some(true)));
    let none = c.page("?before_seq=1").await;
    assert_eq!((none["items"].as_array().unwrap().len(), none["has_older"].as_bool(), none["total_count"].as_i64()), (0, Some(false), Some(60)));

    let uri = format!("/api/threads/{}/messages", c.tid);
    let (code, turn) = c.call("POST", &uri, json!({ "content": "mới", "cli": "claude", "auto_failover": false })).await;
    assert_eq!(code, StatusCode::ACCEPTED, "{turn}");
    assert_eq!((turn["user_seq"].as_i64(), turn["assistant_seq"].as_i64()), (Some(61), Some(62)));
    assert!(turn["run_id"].is_string() && turn["message_id"].is_string() && turn["cli"] == "claude", "{turn}");
    c.idle().await;

    let (code, out) = c.call("POST", &format!("/api/threads/{}/revert", c.tid), json!({ "seq": turn["user_seq"] })).await;
    assert_eq!((code, out["deleted"].as_i64()), (StatusCode::OK, Some(2)), "{out}");
    let after = c.page("").await;
    assert_eq!(after["total_count"], 60);
    assert_eq!(after["items"].as_array().unwrap().last().unwrap()["seq"], 60);
}
