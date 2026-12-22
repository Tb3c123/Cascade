//! Tin gửi CLI: yêu cầu chỉ xuất hiện một lần, và CLI vẫn nhận đủ các tin nó chưa thấy.
mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::{api::build_router, config::AppConfig, db::run_repo, session::store, state::AppState};
use common::{new_test_app, send, setup_active_session, TestApp};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

struct Chat { app: TestApp, router: Router, cookie: String, csrf: String, tid: String }

/// CLI giả: ghi prompt ra `<cli>.prompt`; có tệp `<cli>.limit` thì mở phiên rồi báo hết lượt.
fn fake(app: &TestApp, cli: &str, id_line: &str, reply: &str) -> String {
    let path = app.root.join("bin").join(cli);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let limit = r#"{"type":"error","error":"HTTP 429 rate_limit exceeded"}"#;
    fs::write(&path, format!("#!/bin/sh\n[ \"$1\" = \"-p\" ] || exit 0\nprintf '%s' \"$2\" > \"$0.prompt\"\necho '{id_line}'\n\
        if [ -f \"$0.limit\" ]; then rm \"$0.limit\"; echo '{limit}'; echo 'HTTP 429 rate_limit exceeded' >&2; exit 1; fi\necho '{reply}'\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path.to_string_lossy().into_owned()
}

async fn chat() -> Chat {
    let app = new_test_app();
    let agy_bin = fake(&app, "agy", r#"{"type":"init","conversation_id":"agy-0001"}"#,
        r#"{"type":"step_update","step_update":{"text_delta":"DAP-AGY","thinking_delta":"NGHI-THAM"}}"#);
    let claude_bin = fake(&app, "claude", r#"{"type":"system","subtype":"init","session_id":"cl-0001"}"#,
        r#"{"type":"stream_event","event":{"delta":{"text":"DAP-CLAUDE"}}}"#);
    let cfg = AppConfig { agy_bin, claude_bin, ..app.config.clone() };
    let router = build_router(AppState::new(cfg, app.db.clone()));
    let (cookie, csrf, _) = setup_active_session(&router).await;
    let mut c = Chat { app, router, cookie, csrf, tid: String::new() };
    let (_, t) = c.post("/api/threads".into(), json!({ "title": "Thử" })).await;
    c.tid = t["id"].as_str().unwrap().into();
    c
}

impl Chat {
    async fn post(&self, uri: String, body: Value) -> (StatusCode, Value) {
        let req = Request::post(uri).header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &self.cookie)
            .header("x-csrf-token", &self.csrf).body(Body::from(body.to_string())).unwrap();
        let (code, _, body) = send(&self.router, req).await;
        (code, body)
    }

    async fn say(&self, cli: &str, text: &str, failover: bool) -> String {
        let uri = format!("/api/threads/{}/messages", self.tid);
        let (code, body) = self.post(uri, json!({ "content": text, "cli": cli, "auto_failover": failover })).await;
        assert_eq!(code, StatusCode::ACCEPTED, "{body}");
        for _ in 0..200 {
            tokio::time::sleep(Duration::from_millis(25)).await;
            let tid = self.tid.clone();
            if !self.app.db.run(move |c| cascade_server::db::cli_session_repo::has_active_run(c, &tid)).await.unwrap() { break; }
        }
        tokio::time::sleep(Duration::from_millis(60)).await;
        let prompt = fs::read_to_string(self.app.root.join(format!("bin/{cli}.prompt"))).unwrap();
        assert_eq!(prompt.matches(text).count(), 1, "yêu cầu phải có đúng một lần:\n{prompt}");
        prompt
    }
}

#[tokio::test]
async fn request_is_sent_once_and_a_switched_cli_gets_what_it_missed() {
    let c = chat().await;
    let p = c.say("claude", "TIN-MOT", false).await;
    assert!(!p.contains("Handoff") && !p.contains("Handshake"), "{p}");
    assert_eq!(c.say("claude", "TIN-HAI", false).await, "[Yêu cầu hiện tại]\nTIN-HAI", "cùng CLI thì không kèm gì");

    let p = c.say("agy", "TIN-BA", false).await;
    assert!(["Cross-CLI Handoff", "TIN-MOT", "TIN-HAI", "DAP-CLAUDE"].iter().all(|s| p.contains(s)), "{p}");
    assert_eq!(c.say("agy", "TIN-BON", false).await, "TIN-BON", "agy đã có ngữ cảnh: gửi nguyên văn");

    let p = c.say("claude", "TIN-NAM", false).await;
    assert!(["các tin bạn chưa thấy", "TIN-BA", "TIN-BON", "DAP-AGY"].iter().all(|s| p.contains(s)), "{p}");
    assert!(!p.contains("TIN-HAI") && !p.contains("NGHI-THAM") && !p.contains("CASCADE_THINKING"), "{p}");
}

#[tokio::test]
async fn many_missed_messages_all_arrive() {
    let c = chat().await;
    c.say("agy", "MO-DAU", false).await;
    for i in 10..20 { c.say("claude", &format!("VIEC-{i}"), false).await; }
    let p = c.say("agy", "TIEP-DI", false).await;
    assert!((10..20).all(|i| p.contains(&format!("VIEC-{i}"))), "{p}");
}

#[tokio::test]
async fn rate_limited_cli_later_sees_the_answer_another_cli_gave() {
    let c = chat().await;
    fs::write(c.app.root.join("bin/agy.limit"), "").unwrap();
    c.say("agy", "HET-LUOT", true).await;
    let p = c.say("agy", "LAM-TIEP", false).await;
    assert!(p.contains("DAP-CLAUDE"), "{p}");
}

#[tokio::test]
async fn interrupted_turn_and_wrap_up() {
    let c = chat().await;
    c.say("agy", "XONG-ROI", false).await;
    let tid = c.tid.clone();
    c.app.db.run(move |conn| {
        let (seq, asst, _) = run_repo::begin_turn(conn, &tid, "run_x", "BI-NGAT", "agy", 1)?;
        store::bind(conn, &tid, "agy", "agy-0001", seq, 1)?;
        run_repo::finish_assistant_message(conn, &asst, "agy", "", "failed", 2)
    }).await.unwrap();
    let p = c.say("agy", "TIEP-TUC", false).await;
    assert!(p.contains("BI-NGAT") && !p.contains("XONG-ROI"), "tin của lượt bị ngắt được nhắc lại: {p}");

    let (_, r) = c.post(format!("/api/threads/{}/rollover", c.tid), json!({})).await;
    let c = Chat { tid: r["new_thread"]["id"].as_str().unwrap().into(), ..c };
    let p = c.say("agy", "CHAT-MOI", false).await;
    assert!(p.contains("[Bàn giao Cascade]") && !p.contains("Handoff") && !p.contains("NGHI-THAM"), "{p}");
}
