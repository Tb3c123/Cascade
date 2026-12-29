//! `GET context-detail`: đủ 3 CLI, không chạy CLI nào, phần ước lượng không vượt số đo thật.
#![cfg(unix)]
mod common;
mod inspector_rig;

use axum::http::{Method, StatusCode};
use inspector_rig::{card, rig, used_model};
use serde_json::{json, Value};
use std::fs;

fn sum(card: &Value) -> i64 {
    card["breakdown"]["categories"].as_array().unwrap().iter().map(|c| c["tokens"].as_i64().unwrap()).sum()
}

#[tokio::test]
async fn returns_three_clis_without_running_any() {
    let r = rig().await;
    let d = r.detail().await;
    let order: Vec<_> = d["clis"].as_array().unwrap().iter().map(|c| c["cli"].as_str().unwrap()).collect();
    assert_eq!((&d["thread_id"], &d["active_cli"], order), (&json!("t"), &json!("codex"), vec!["codex", "claude", "agy"]));
    for c in d["clis"].as_array().unwrap() {
        for key in ["cli", "has_session", "native_id", "model", "turn_count", "state", "used", "window", "window_source", "rotate",
            "last_compacted_at", "segment", "compact_supported", "compact_reason", "breakdown", "groups", "note"] {
            assert!(c.get(key).is_some(), "{} thiếu {key}", c["cli"]);
        }
    }
    let claude = card(&d, "claude");
    assert_eq!((&claude["state"], &claude["used"], &claude["window"], sum(claude)), (&json!("idle"), &json!(90_000), &json!(200_000), 90_000));
    assert_eq!((&claude["breakdown"]["source"], &claude["breakdown"]["scaled"]), (&json!("estimated"), &json!(false)));
    let agy = card(&d, "agy");
    assert_eq!((&agy["state"], &agy["used"], &agy["breakdown"], &agy["rotate"]["remaining"]), (&json!("no_session"), &Value::Null, &Value::Null, &Value::Null));
    assert_eq!(["agy", "claude", "codex"].map(|c| r.calls(c)), [0, 0, 0]);
    let (code, _) = r.call(Method::GET, "/api/threads/khong-co/context-detail", Value::Null, false).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn estimates_shrink_to_the_measured_total() {
    let r = rig().await;
    let codex = card(&r.detail().await, "codex").clone();
    assert_eq!((&codex["breakdown"]["scaled"], &codex["breakdown"]["total"], sum(&codex)), (&json!(true), &json!(50), 50));
}

#[tokio::test]
async fn memory_files_say_whether_they_are_loaded() {
    let r = rig().await;
    let d = r.detail().await;
    let files = |cli: &str| card(&d, cli)["groups"]["memory"].as_array().unwrap().iter()
        .map(|m| (m["name"].as_str().unwrap().to_string(), m["loaded"] == true, m["note"].as_str().unwrap_or("").to_string())).collect::<Vec<_>>();
    let f = |name: &str, loaded: bool| (name.to_string(), loaded, if loaded { String::new() } else { "Chỉ nạp khi mở".into() });
    assert_eq!(files("claude"), [f("CLAUDE.md", true), f("AGENTS.md", true), f("MEMORY.md", false)]);
    assert_eq!(files("codex"), [f("AGENTS.md", true), f("MEMORY.md", false)]);
    fs::write(r.app.root.join("Workspace/Cascade/CLAUDE.md"), "Đọc AGENTS.md\n").unwrap();
    let d = r.detail().await;
    assert_eq!(card(&d, "claude")["groups"]["memory"][1]["loaded"], false, "không gọi @ thì claude không nạp");
    let mcp: Vec<_> = card(&d, "agy")["groups"]["mcp"].as_array().unwrap().iter().map(|m| m["name"].clone()).collect();
    assert!(mcp.contains(&json!("Cascade context")), "{mcp:?}");
}

#[tokio::test]
async fn remote_threads_expose_nothing_of_this_machine() {
    let r = rig().await;
    r.db(|c| { c.execute("UPDATE threads SET is_remote_run = 1", []).unwrap(); }).await;
    for c in r.detail().await["clis"].as_array().unwrap() {
        assert_eq!(c["groups"], json!({ "mcp": [], "skills": [], "plugins": [], "memory": [], "deferred": [] }), "{}", c["cli"]);
        assert!(c["note"].as_str().unwrap().contains("máy khác"));
    }
}

#[tokio::test]
async fn reads_model_segment_and_last_compaction() {
    let r = rig().await;
    let dir = r.app.config.claude_home.join("projects/-w");
    fs::create_dir_all(&dir).unwrap();
    let mark = |at: &str| json!({ "type": "system", "subtype": "compact_boundary", "timestamp": at, "compactMetadata": { "trigger": "auto" } }).to_string();
    let talk = json!({ "type": "user", "timestamp": "2026-12-23T00:00:00.000Z", "message": { "content": "compact_boundary" } });
    fs::write(dir.join("c1.jsonl"), [mark("2026-12-21T00:00:00.000Z"), mark("2026-12-22T15:14:43.101Z"), talk.to_string()].join("\n")).unwrap();
    r.db(|c| {
        used_model(c, "claude", "sonnet[1m]");
        c.execute("UPDATE thread_segments SET cli = 'claude'", []).unwrap();
        c.execute("UPDATE thread_cli_sessions SET created_by_app = 0 WHERE cli = 'codex'", []).unwrap();
    }).await;
    let d = r.detail().await;
    let c = card(&d, "claude");
    assert_eq!((&c["last_compacted_at"], &c["segment"], &c["model"]), (&json!(1_797_952_483), &json!(1), &json!("sonnet[1m]")));
    assert_eq!((&c["window"], &c["window_source"], &c["rotate"]["limit"]), (&json!(1_000_000), &json!("model"), &json!(250_000)));
    assert_eq!(card(&d, "codex")["rotate"]["limit"], 0, "phiên gắn tay không tự làm mới");
}
