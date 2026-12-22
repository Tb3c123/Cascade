//! Giới hạn lượt: đếm theo từng phiên CLI, và mức cảnh báo do máy chủ trả về.

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use cascade_server::db::cli_session_repo::{attach_cli_session, list_cli_sessions};
use cascade_server::db::{run_repo, settings_repo};
use cascade_server::session::store;
use cascade_server::storage::scan;
use common::{new_test_app, send, setup_active_session};
use rusqlite::Connection;
use std::fs;

fn seed(c: &Connection) {
    c.execute("INSERT INTO threads (id,title,created_at,updated_at) VALUES ('t','T',0,0)", []).unwrap();
}

/// Một lượt hoàn chỉnh: tin người dùng, câu trả lời và số đếm của phiên.
fn turn(c: &Connection, cli: &str, native: &str) {
    let (_, id, seq) = run_repo::begin_turn(c, "t", &format!("r{cli}{native}"), "hỏi", cli, 1).unwrap();
    store::bind(c, "t", cli, native, seq - 1, 1).unwrap();
    run_repo::finish_assistant_message(c, &id, cli, "đáp", "complete", 1).unwrap();
    run_repo::upsert_session_progress(c, "t", cli, native, seq, 1, 1).unwrap();
}

fn counts(c: &Connection) -> Vec<(String, i64, Option<i64>)> {
    list_cli_sessions(c, "t").unwrap().into_iter().map(|s| (s.cli, s.turn_count, s.last_message_seq)).collect()
}

#[tokio::test]
async fn another_native_session_counts_from_zero() {
    let app = new_test_app();
    app.db.run(|c| {
        seed(c);
        for _ in 0..3 { turn(c, "claude", "n1"); }
        attach_cli_session(c, "t", "claude", "n1", false, 2)?;
        assert_eq!(counts(c), [("claude".into(), 3, Some(6))], "gắn lại đúng phiên thì giữ số đếm");
        attach_cli_session(c, "t", "claude", "n2", false, 2)?;
        assert_eq!(counts(c), [("claude".into(), 0, None)]);
        turn(c, "claude", "n2");
        turn(c, "claude", "n3");
        assert_eq!(counts(c)[0].1, 1, "CLI tự mở phiên mới cũng đếm lại");
        Ok(())
    }).await.unwrap();
}

#[tokio::test]
async fn revert_subtracts_only_the_turns_of_each_cli() {
    let app = new_test_app();
    app.db.run(|c| {
        seed(c);
        for cli in ["agy", "claude", "claude", "agy", "claude"] { turn(c, cli, "n"); }
        assert_eq!(counts(c), [("agy".into(), 2, Some(8)), ("claude".into(), 3, Some(10))]);
        run_repo::revert_from_seq(c, "t", 9, false)?;
        assert_eq!(counts(c), [("agy".into(), 2, Some(8)), ("claude".into(), 2, Some(8))]);
        run_repo::revert_from_seq(c, "t", 5, false)?;
        assert_eq!(counts(c), [("agy".into(), 1, Some(4)), ("claude".into(), 1, Some(4))]);
        assert_eq!(run_repo::revert_from_seq(c, "t", 1, true)?, (4, 2));
        Ok(())
    }).await.unwrap();
}

#[tokio::test]
async fn thread_detail_reports_levels_per_cli_from_saved_settings() {
    let app = new_test_app();
    let (cookie, _, _) = setup_active_session(&app.router).await;
    app.db.run(|c| {
        seed(c);
        for (cli, n, tokens) in [("agy", 2, None), ("claude", 1, Some(332_000)), ("codex", 3, Some(332_000))] {
            attach_cli_session(c, "t", cli, cli, true, 1)?;
            c.execute("UPDATE thread_cli_sessions SET turn_count = ?1, ctx_tokens = ?2 WHERE cli = ?3", rusqlite::params![n, tokens, cli]).unwrap();
        }
        let mut cfg = serde_json::to_value(cascade_server::orchestrator::settings::OrchestratorSettings::default()).unwrap();
        // Dạng lưu của 0.15: có ngưỡng MB và token cũ, chưa có `remind_tokens`.
        cfg["context_guard"] = serde_json::json!({"warn_turns": 2, "rollover_turns": 3, "warn_bytes": 1, "rollover_bytes": 1, "warn_tokens": 1, "rollover_tokens": 1});
        settings_repo::save_orchestrator_json(c, &cfg.to_string(), 1)
    }).await.unwrap();
    let req = Request::get("/api/threads/t").header("cookie", cookie).body(Body::empty()).unwrap();
    let (code, _, body) = send(&app.router, req).await;
    assert_eq!(code, StatusCode::OK);
    let levels: Vec<_> = body["native_sessions"].as_array().unwrap().iter()
        .map(|s| (s["cli"].as_str().unwrap(), s["guard"].as_str().unwrap(), s["over_tokens"].as_bool().unwrap())).collect();
    assert_eq!(levels, [("agy", "warn", false), ("claude", "none", false), ("codex", "rollover_due", true)]);
}

#[test]
fn codex_context_comes_from_the_last_model_call() {
    let dir = std::env::temp_dir().join(format!("cascade_codex_ctx_{}", std::process::id()));
    let day = dir.join("2026/12/22");
    fs::create_dir_all(&day).unwrap();
    let line = |n: i64| format!("{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"token_count\",\"info\":{{\"total_token_usage\":{{\"input_tokens\":999999}},\"last_token_usage\":{{\"input_tokens\":{n}}}}}}}}}\n");
    fs::write(day.join("rollout-x-abc.jsonl"), [line(17_254), line(40_000), "{\"payload\":{\"info\":null}}\n".into()].concat()).unwrap();
    assert_eq!(scan::codex_context(&dir, "abc"), Some(40_000));
    assert_eq!(scan::codex_context(&dir, "khác"), None);
    fs::remove_dir_all(&dir).unwrap();
}
