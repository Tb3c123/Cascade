//! Lịch chạy: CRUD, giờ Việt Nam, quyền của MCP, tự tạm dừng sau 3 lỗi và không chạy chồng.
#[allow(dead_code)]
mod common;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::api::build_router;
use cascade_server::auth::unix_now;
use cascade_server::scheduler::worker;
use cascade_server::state::AppState;
use common::{new_test_app, send, setup_active_session, TestApp};
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

struct Api { app: TestApp, st: AppState, router: Router, cookie: String, csrf: String }

/// `claude`: thân script giả làm CLI claude; hai CLI kia không tồn tại.
async fn api(claude: &str) -> Api {
    let app = new_test_app();
    let bin = app.root.join("claude-bin");
    std::fs::write(&bin, format!("#!/bin/sh\n[ \"$1\" = auth ] && exit 0\n{claude}\n")).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut cfg = app.config.clone();
    cfg.claude_bin = bin.to_string_lossy().into_owned();
    let st = AppState::new(cfg, app.db.clone());
    let router = build_router(st.clone());
    let (cookie, csrf, _) = setup_active_session(&router).await;
    Api { app, st, router, cookie, csrf }
}

impl Api {
    async fn call(&self, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let req = Request::builder().method(method).uri(path).header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &self.cookie).header("x-csrf-token", &self.csrf)
            .header("x-internal-token", &self.st.internal_token).body(Body::from(body.to_string())).unwrap();
        let (code, _, out) = send(&self.router, req).await;
        (code, out)
    }
    async fn create(&self, extra: Value) -> Value {
        let mut body = json!({ "title": "Dung lượng", "prompt": "Kiểm tra", "cli": "claude", "cron_expr": "0 8 * * *" });
        body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        let (code, out) = self.call("POST", "/api/schedules", body).await;
        assert_eq!(code, StatusCode::CREATED, "{out}");
        out["item"].clone()
    }
    async fn only(&self) -> Value { self.call("GET", "/api/schedules", Value::Null).await.1["items"][0].clone() }
    async fn settled(&self) -> Value {
        for _ in 0..100 {
            let s = self.only().await;
            if s["last_status"] != "running" && !self.st.schedules.contains(s["id"].as_str().unwrap()) { return s; }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("lịch không kết thúc: {}", self.only().await);
    }
}

#[tokio::test]
async fn crud_validates_and_keeps_vietnam_time() {
    let a = api("exit 1").await;
    let s = a.create(json!({ "workspace_id": "cascade" })).await;
    let next = s["next_run_at"].as_i64().unwrap();
    assert_eq!((next + 25_200).rem_euclid(86_400), 8 * 3600, "08:00 giờ Việt Nam");
    assert!(next > unix_now() && next <= unix_now() + 86_400);
    let base = json!({ "title": "x", "prompt": "y" });
    for (extra, word) in [(json!({}), "cron_expr"), (json!({ "cron_expr": "0 8 * *" }), "5 trường"), (json!({ "cron_expr": "61 * * * *" }), "phút"),
        (json!({ "run_once_at": 1000 }), "đã qua"), (json!({ "cron_expr": "0 8 * * *", "run_once_at": 1000 }), "một kiểu"),
        (json!({ "cron_expr": "0 8 * * *", "cli": "gpt" }), "gpt"), (json!({ "cron_expr": "0 8 * * *", "title": " " }), "Tên lịch")] {
        let mut body = base.clone();
        body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        let (code, out) = a.call("POST", "/api/schedules", body).await;
        assert_eq!(code, StatusCode::BAD_REQUEST, "{extra}");
        assert!(out["error"]["message"].as_str().unwrap().contains(word), "{out}");
    }
    let path = format!("/api/schedules/{}", s["id"].as_str().unwrap());
    let off = a.call("PATCH", &path, json!({ "enabled": false, "title": "Mới" })).await.1["item"].clone();
    assert_eq!((&off["title"], &off["next_run_at"], &off["cron_expr"]), (&json!("Mới"), &Value::Null, &json!("0 8 * * *")));
    let at = unix_now() + 3600;
    let once = a.call("PATCH", &path, json!({ "enabled": true, "run_once_at": at, "workspace_id": null })).await.1["item"].clone();
    assert_eq!((&once["next_run_at"], &once["cron_expr"], &once["workspace_id"]), (&json!(at), &Value::Null, &Value::Null));
    assert_eq!(a.call("DELETE", &path, Value::Null).await, (StatusCode::OK, json!({ "ok": true })));
    assert_eq!(a.call("GET", &format!("{path}/runs"), Value::Null).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn three_failures_pause_and_enabling_resets() {
    let a = api("echo hong >&2; exit 1").await;
    let s = a.create(json!({ "workspace_id": "cascade", "thread_mode": "reuse" })).await;
    let path = format!("/api/schedules/{}", s["id"].as_str().unwrap());
    let mut threads = std::collections::HashSet::new();
    for n in 1..=3 {
        let (code, out) = a.call("POST", &format!("{path}/run"), json!({})).await;
        assert_eq!(code, StatusCode::OK, "{out}");
        threads.insert(out["thread_id"].as_str().unwrap().to_string());
        let now = a.settled().await;
        assert_eq!((&now["fail_streak"], &now["last_status"]), (&json!(n), &json!("failed")), "{now}");
        assert_eq!(now["enabled"], json!(n < 3));
    }
    assert_eq!(threads.len(), 1, "reuse chạy tiếp trong một chat");
    assert!(a.only().await["next_run_at"].is_null());
    let runs = a.call("GET", &format!("{path}/runs"), Value::Null).await.1;
    assert_eq!(runs["items"].as_array().unwrap().len(), 3);
    assert!(runs["items"][0]["error"].is_string() && runs["items"][0]["finished_at"].is_i64());
    let on = a.call("PATCH", &path, json!({ "enabled": true })).await.1["item"].clone();
    assert_eq!((&on["fail_streak"], on["next_run_at"].is_i64()), (&json!(0), true));
}

#[tokio::test]
async fn due_once_runs_real_turn_without_overlap_then_stops() {
    let a = api("sleep 1\necho '{\"type\":\"stream_event\",\"event\":{\"delta\":{\"text\":\"Xong\"}}}'\necho '{\"type\":\"result\"}'").await;
    let s = a.create(json!({ "cron_expr": null, "run_once_at": unix_now() + 3600, "execution_mode": "plan" })).await;
    let id = s["id"].as_str().unwrap().to_string();
    a.app.db.run(|c| { c.execute("UPDATE schedules SET next_run_at = 1", []).unwrap(); Ok(()) }).await.unwrap();
    worker::run_due(&a.st).await;
    let begun = async { while !a.st.schedules.contains(&id) { tokio::time::sleep(Duration::from_millis(5)).await; } };
    tokio::time::timeout(Duration::from_secs(5), begun).await.expect("lịch tới giờ phải chạy");
    assert_eq!(a.call("POST", &format!("/api/schedules/{id}/run"), json!({})).await.0, StatusCode::CONFLICT);
    let done = a.settled().await;
    assert_eq!((&done["last_status"], &done["enabled"], &done["run_count"]), (&json!("success"), &json!(false), &json!(1)), "{done}");
    let tid = done["last_thread_id"].as_str().unwrap();
    let msgs = a.call("GET", &format!("/api/threads/{tid}/messages"), Value::Null).await.1.to_string();
    assert!(msgs.contains("[Lịch chạy: Dung lượng]") && msgs.contains("Xong"), "{msgs}");
}

#[tokio::test]
async fn mcp_needs_token_and_never_exceeds_caller_mode() {
    let mut a = api("exit 1").await;
    a.app.db.run(|c| { c.execute_batch("INSERT INTO threads (id,title,workspace_id,execution_mode,created_at,updated_at)
        VALUES ('t','L','cascade','plan',0,0)").unwrap(); Ok(()) }).await.unwrap();
    let body = json!({ "caller_thread_id": "t", "title": "Lịch", "prompt": "x", "cron_expr": "0 18 * * 5",
        "execution_mode": "turbo", "thread_mode": "reuse" });
    let (code, out) = a.call("POST", "/internal/schedules/create", body.clone()).await;
    assert_eq!(code, StatusCode::OK, "{out}");
    let item = &out["item"];
    assert_eq!((&item["execution_mode"], &item["workspace_id"], &item["thread_id"]), (&json!("plan"), &json!("cascade"), &json!("t")));
    let id = item["id"].clone();
    for (action, on) in [("disable", false), ("enable", true)] {
        let res = a.call("POST", "/internal/schedules/manage", json!({ "id": id, "action": action })).await.1;
        assert_eq!((&res["item"]["enabled"], res["item"]["next_run_at"].is_i64()), (&json!(on), on));
    }
    assert_eq!(a.call("POST", "/internal/schedules/manage", json!({ "id": id, "action": "xoa" })).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(a.call("POST", "/internal/schedules/list", json!({})).await.1["items"].as_array().unwrap().len(), 1);
    assert_eq!(a.call("POST", "/internal/schedules/manage", json!({ "id": id, "action": "delete" })).await.1, json!({ "ok": true }));
    a.st.internal_token = "sai".into();
    for what in ["create", "list", "manage"] {
        let sent = if what == "manage" { json!({ "id": "x", "action": "enable" }) } else { body.clone() };
        assert_eq!(a.call("POST", &format!("/internal/schedules/{what}"), sent).await.0, StatusCode::UNAUTHORIZED);
    }
}
