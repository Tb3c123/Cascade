//! `POST context-detail/measure`: chạy trên bản sao, gộp yêu cầu trùng, nhường lượt chat, báo lỗi rõ.
#![cfg(unix)]
mod common;
mod inspector_rig;

use axum::http::{Method, StatusCode};
use cascade_server::db::run_repo;
use inspector_rig::{card, exists, rig, used_model};
use serde_json::{json, Value};

const URI: &str = "/api/threads/t/context-detail/measure";

#[tokio::test]
async fn measures_a_throwaway_fork_with_the_session_setup() {
    let r = rig().await;
    r.db(|c| used_model(c, "claude", "haiku")).await;
    let c = r.measure(false).await;
    assert_eq!((&c["cli"], &c["state"], &c["used"], &c["window"], &c["window_source"]),
        (&json!("claude"), &json!("idle"), &json!(90_000), &json!(400_000), &json!("measured")));
    let b = &c["breakdown"];
    assert_eq!((&b["source"], &b["total"], b["measured_at"].is_i64()), (&json!("measured"), &json!(23_600), true));
    let kinds: Vec<_> = b["categories"].as_array().unwrap().iter().map(|x| (x["kind"].as_str().unwrap(), x["counts"] == true)).collect();
    assert_eq!(kinds, [("system_prompt", true), ("messages", true), ("free_space", false), ("autocompact_buffer", false)]);
    assert_eq!((&c["groups"]["deferred"][0]["tokens"], &c["groups"]["memory"][0]["tokens"]), (&json!(36_500), &json!(1300)));
    let args = r.args();
    for want in ["-p\n/context\n", "--output-format\njson\n", "\n-r\nc1\n", "--fork-session\n--no-session-persistence\n", "--model\nhaiku\n", "--append-system-prompt\n"] {
        assert!(args.contains(want), "thiếu {want:?}: {args}");
    }
    assert!(!args.contains("stream-json") && !args.contains("--verbose"));
    let mcp = args.lines().find(|l| l.contains("cascade-mcp-t-ctx_")).expect("tệp MCP riêng cho lượt đo");
    assert!(!exists(mcp), "đo xong phải xóa tệp MCP tạm");
}

#[tokio::test]
async fn repeated_requests_share_one_run() {
    let r = rig().await;
    r.wait("0.4");
    let (a, b, busy) = tokio::join!(r.measure(false), r.measure(true), async {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        card(&r.detail().await, "claude")["state"].clone()
    });
    assert_eq!((&a["breakdown"], r.calls("claude"), busy), (&b["breakdown"], 1, json!("measuring")));
    assert_eq!(card(&r.detail().await, "claude")["breakdown"]["source"], "measured");
    r.measure(false).await;
    assert_eq!(r.calls("claude"), 1);
    r.measure(true).await;
    assert_eq!(r.calls("claude"), 2);
    r.db(|c| { c.execute("UPDATE thread_cli_sessions SET turn_count = 8", []).unwrap(); }).await;
    assert_eq!(card(&r.detail().await, "claude")["breakdown"]["source"], "estimated", "thêm lượt thì số cũ hết dùng");
    r.measure(false).await;
    assert_eq!(r.calls("claude"), 3);
}

#[tokio::test]
async fn an_active_run_returns_the_cache_and_never_spawns() {
    let r = rig().await;
    r.measure(false).await;
    r.db(|c| { run_repo::begin_turn(c, "t", "r", "hỏi", "claude", 1).unwrap(); }).await;
    let c = r.measure(true).await;
    assert_eq!((&c["state"], &c["breakdown"]["source"], r.calls("claude")), (&json!("running"), &json!("measured"), 1));
    r.st.inspector.forget("t", "claude");
    let c = r.measure(true).await;
    assert_eq!((&c["state"], &c["breakdown"]["source"], r.calls("claude")), (&json!("running"), &json!("estimated"), 1));
}

#[tokio::test]
async fn failures_explain_themselves() {
    let r = rig().await;
    let result = |text: &str, bad: bool| json!({ "type": "result", "is_error": bad, "result": text }).to_string();
    for (out, why) in [(result("Bảng kiểu mới", false), "đổi dạng bảng"), (result("No conversation found", true), "No conversation found"), (String::new(), "không trả kết quả")] {
        r.output(&out);
        let c = r.measure(true).await;
        assert_eq!((&c["breakdown"], &c["used"]), (&Value::Null, &json!(90_000)));
        assert!(c["note"].as_str().unwrap().contains(why), "{c}");
    }
    let runs = r.calls("claude");
    r.measure(false).await;
    assert_eq!(r.calls("claude"), runs, "lỗi được nhớ 30 giây");
}

#[tokio::test]
async fn guards_csrf_other_clis_and_missing_sessions() {
    let r = rig().await;
    let post = |cli: &'static str, csrf| r.call(Method::POST, URI, json!({ "cli": cli }), csrf);
    assert_eq!(post("claude", false).await.0, StatusCode::FORBIDDEN);
    assert_eq!((post("agy", true).await.0, post("codex", true).await.0), (StatusCode::BAD_REQUEST, StatusCode::BAD_REQUEST));
    r.db(|c| { c.execute("DELETE FROM thread_cli_sessions", []).unwrap(); }).await;
    assert_eq!(post("claude", true).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(["agy", "claude", "codex"].map(|c| r.calls(c)), [0, 0, 0]);
}

#[tokio::test]
async fn compacting_drops_the_measurement() {
    let r = rig().await;
    r.measure(false).await;
    assert_eq!(r.st.inspector.len(), 1);
    r.output(&json!({ "subtype": "compact_boundary", "session_id": "c1", "compact_metadata": { "post_tokens": 90_000 } }).to_string());
    assert_eq!(r.call(Method::POST, "/api/threads/t/compact", json!({ "cli": "claude" }), true).await.0, StatusCode::OK);
    assert_eq!((r.st.inspector.len(), &card(&r.detail().await, "claude")["breakdown"]["source"]), (0, &json!("estimated")));
}
