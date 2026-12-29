//! Cách ly lịch sử: `NULL`, `__root__`, dự án khác, lượt từ máy khác; và trần dung lượng.
mod common;
mod history_rig;

use axum::http::StatusCode;
use history_rig::{rig, thread, turn, Rig};
use serde_json::{json, Value};

const SEARCH: &str = "/internal/history/search";
const READ: &str = "/internal/history/read";

async fn seeded() -> Rig {
    let r = rig();
    r.db(|c| {
        for (id, ws, remote) in [("free1", None, false), ("free2", None, false), ("blank", Some(""), false), ("root1", Some("__root__"), false),
            ("root2", Some("__root__"), false), ("a1", Some("a"), false), ("a2", Some("a"), false), ("a_far", Some("a"), true), ("b1", Some("b"), false)] {
            thread(c, id, ws, remote);
            turn(c, id, "mốc chung", "ok");
        }
        c.execute("UPDATE threads SET archived_at = 5 WHERE id = 'a2'", []).unwrap();
    }).await;
    r
}

async fn seen(r: &Rig, me: &str, scope: &str) -> Vec<String> {
    // `workspace_id` do nơi gọi gửi phải bị bỏ qua.
    let mut ids = r.refs(json!({ "thread_id": me, "query": "mốc chung", "scope": scope, "limit": 10, "workspace_id": "b" })).await;
    ids.iter_mut().for_each(|id| *id = id.trim_end_matches("#1").to_string());
    ids.sort();
    ids
}

#[tokio::test]
async fn search_stays_inside_the_callers_project() {
    let r = seeded().await;
    for (me, want) in [("free1", vec!["free1"]), ("blank", vec!["blank"]), ("root1", vec!["root1", "root2"]),
        ("a1", vec!["a1", "a2"]), ("b1", vec!["b1"]), ("a_far", vec!["a_far"])] {
        assert_eq!(seen(&r, me, "project").await, want, "{me}");
        assert_eq!(seen(&r, me, "chat").await, [me], "{me}");
    }
    let out = r.ask(SEARCH, json!({ "thread_id": "a1", "query": "mốc chung" })).await;
    let archived = out["items"].as_array().unwrap().iter().find(|i| i["ref"] == "a2#1").unwrap().clone();
    assert_eq!((&archived["archived"], &archived["title"], &archived["time"]), (&json!(true), &json!("a2"), &json!("1970-01-01 07:03")));
}

#[tokio::test]
async fn read_refuses_threads_outside_the_project() {
    let r = seeded().await;
    for (me, target, ok) in [("a1", "a2", true), ("a1", "a1", true), ("a1", "a_far", false), ("a1", "b1", false), ("a1", "free1", false),
        ("free1", "free2", false), ("free1", "root1", false), ("root1", "free1", false), ("blank", "free1", false), ("a_far", "a1", false),
        ("a_far", "a_far", true), ("a1", "khong_co", false)] {
        let (code, out) = r.post(READ, &r.token, json!({ "thread_id": me, "ref": format!("{target}#1") })).await;
        assert_eq!(code, if ok { StatusCode::OK } else { StatusCode::NOT_FOUND }, "{me} → {target}: {out}");
    }
    for uri in [SEARCH, READ] {
        let body = json!({ "thread_id": "a1", "query": "mốc", "ref": "a1#1" });
        assert_eq!(r.post(uri, "sai", body.clone()).await.0, StatusCode::UNAUTHORIZED);
        let (code, _) = r.post(uri, &r.token, json!({ "thread_id": "khong_co", "query": "mốc", "ref": "a1#1" })).await;
        assert_eq!(code, StatusCode::NOT_FOUND);
    }
    for bad in [json!({ "query": "\"*(" }), json!({ "query": "mốc", "scope": "all" })] {
        let mut body = bad.clone();
        body["thread_id"] = json!("a1");
        assert_eq!(r.post(SEARCH, &r.token, body).await.0, StatusCode::BAD_REQUEST, "{bad}");
    }
}

#[tokio::test]
async fn responses_are_capped_and_a_long_message_can_be_read_to_the_end() {
    let r = rig();
    let long: String = (0..9_000).map(|i| format!("đoạn\"{i}\n")).collect();
    let expect = long.trim().to_string();
    r.db(move |c| {
        thread(c, "t", None, false);
        for i in 0..12 { turn(c, "t", &format!("mốc {i} {}", "ữ\"".repeat(400)), "ok"); }
        turn(c, "t", "dài", &format!("[CASCADE_THINKING]kín[/CASCADE_THINKING]{long}"));
    }).await;
    let out = r.ask(SEARCH, json!({ "thread_id": "t", "query": "mốc", "limit": 50 })).await;
    let n = out["items"].as_array().unwrap().len();
    assert!(out.to_string().len() <= 6 * 1024 && (1..=10).contains(&n), "{n} mục, {} byte", out.to_string().len());
    assert!(out["items"][0]["snippet"].as_str().unwrap().chars().count() <= 240);

    let (mut text, mut calls) = (String::new(), 0);
    let mut body: Value = json!({ "thread_id": "t", "ref": "t", "from_seq": 25 });
    loop {
        let out = r.ask(READ, body).await;
        assert!(out.to_string().len() <= 16 * 1024, "{}", out.to_string().len());
        for item in out["items"].as_array().unwrap().iter().filter(|i| i["seq"] == 26) { text.push_str(item["text"].as_str().unwrap()); }
        calls += 1;
        if out["next"].is_null() { break; }
        body = json!({ "thread_id": "t", "ref": out["next"]["ref"] });
    }
    assert!(calls > 5 && text == expect, "đọc nối {calls} lần phải đủ nguyên văn");
    let near = r.ask(READ, json!({ "thread_id": "t", "ref": "t#5", "around": 1 })).await;
    assert_eq!(near["items"].as_array().unwrap().iter().map(|i| i["seq"].as_i64().unwrap()).collect::<Vec<_>>(), [4, 5, 6]);
}
