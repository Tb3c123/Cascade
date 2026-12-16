//! Prompt bàn giao của Wrap-up: lấy khối CLI viết, bản dự phòng, không đụng context.md.
mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::db::thread_repo::{MessageRow, ThreadRow};
use cascade_server::orchestrator::handoff_prompt::{fallback, from_reply, MARKER};
use common::{new_test_app, send, setup_active_session};
use serde_json::{json, Value};
use std::fs;

fn msg(role: &str, content: &str) -> MessageRow {
    MessageRow { id: "m".into(), thread_id: "t".into(), seq: 1, run_id: "r".into(), role: role.into(),
        cli: None, content: content.into(), status: "complete".into(), created_at: 0 }
}

#[test]
fn block_is_taken_only_from_the_wrap_up_reply() {
    let reply = "Đây:\n~~~handoff\nViệc còn lại: A\n```sh\nls\n```\n~~~\nXong.";
    let got = from_reply(&[msg("user", "[Wrap-up] viết"), msg("assistant", reply)]).expect("có khối");
    assert_eq!(got, format!("{MARKER}\nViệc còn lại: A\n```sh\nls\n```"));
    assert!(from_reply(&[msg("user", "hỏi khác"), msg("assistant", reply)]).is_none());
    assert!(from_reply(&[msg("user", "[Wrap-up] viết"), msg("assistant", "~~~handoff\ndở dang")]).is_none());
}

#[tokio::test]
async fn wrap_up_keeps_context_and_carries_the_note() {
    let base = new_test_app();
    let router = base.router.clone();
    let (cookie, csrf, _) = setup_active_session(&router).await;
    let post = |uri: String, body: Value| {
        Request::post(uri).header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &cookie)
            .header("x-csrf-token", &csrf).body(Body::from(body.to_string())).unwrap()
    };
    let (_, _, thread) = send(&router, post("/api/threads".into(), json!({ "title": "Gốc" }))).await;
    let id = thread["id"].as_str().unwrap();
    let data = base.root.join("data");
    let context = data.join("workspaces/sandbox/context.md");
    fs::create_dir_all(context.parent().unwrap()).unwrap();
    fs::write(&context, "ghi chú dự án\n").unwrap();
    fs::create_dir_all(data.join("runs").join(id)).unwrap();
    fs::write(data.join("runs").join(id).join("handoff_note.md"), "nhớ việc B\n").unwrap();
    let uri = format!("/api/threads/{id}/rollover");
    let (_, _, ask) = send(&router, post(uri.clone(), json!({ "prepare": true }))).await;
    assert_eq!(ask["needs_handoff"], true, "{ask}");
    let (status, _, done) = send(&router, post(uri.clone(), json!({}))).await;
    assert_eq!(status, StatusCode::OK);
    let prompt = done["handoff_prompt"].as_str().unwrap();
    assert!(prompt.starts_with(MARKER) && prompt.contains("nhớ việc B"), "{prompt}");
    assert_eq!(fs::read_to_string(&context).unwrap(), "ghi chú dự án\n");
    let next = done["new_thread"]["id"].as_str().unwrap();
    assert_eq!(fs::read_to_string(data.join("runs").join(next).join("handoff_note.md")).unwrap(), "nhớ việc B\n");
    // Bấm lại: dùng lại chat đã tạo, vẫn điền prompt vì chat mới còn trống.
    let (_, _, again) = send(&router, post(uri, json!({ "prepare": true }))).await;
    assert_eq!(again["new_thread"]["id"], done["new_thread"]["id"]);
    assert_eq!(again["handoff_prompt"], done["handoff_prompt"]);
    // Wrap-up chat mới còn trống vẫn mang theo bàn giao cũ.
    let row: ThreadRow = {
        let cfg = rusqlite::Connection::open(data.join("cascade.db")).unwrap();
        cascade_server::db::thread_repo::get_thread(&cfg, next).unwrap().unwrap()
    };
    assert!(fallback(&row, &[], "").contains("nhớ việc B"));
}
