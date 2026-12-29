//! 0.44.1: tự làm mới phiên CLI trong cùng chat, và Wrap-up đã bỏ.
#![cfg(unix)]
mod common;
mod rotate_rig;

use axum::http::StatusCode;
use cascade_server::auth::unix_now;
use cascade_server::db::{cli_session_repo::{list_cli_sessions, CliSessionRow}, thread_repo};
use cascade_server::history::segments;
use cascade_server::session::{context_size::ContextGuardConfig, rotate::{apply, due, Rotation}};
use cascade_server::storage::scan;
use rotate_rig::{rig, turn, Rig};
use serde_json::{json, Value};
use std::fs;

/// Phiên nghỉ rất lâu: thời gian nghỉ không còn là lý do làm mới.
fn row(cli: &str, turns: i64, ctx_tokens: Option<i64>) -> CliSessionRow {
    CliSessionRow {
        thread_id: "t".into(), cli: cli.into(), native_id: "n".into(), created_by_app: true, last_message_seq: None,
        turn_count: turns, est_bytes: 0, updated_at: 0, ctx_tokens, ctx_hash: None, ctx_turn: 0,
    }
}

#[test]
fn thresholds() {
    let (heavy, turns) = (Some("heavy"), Some("turns"));
    for (cli, model, window, tokens, want) in [
        ("claude", "sonnet[1m]", None, 249_999, None), ("claude", "sonnet[1m]", None, 250_000, heavy),
        ("claude", "opus", None, 139_999, None), ("claude", "opus", None, 140_000, heavy),
        ("claude", "opus", None, 210_000, None), ("claude", "opus", None, 250_000, heavy),
        ("codex", "", None, 139_999, None), ("codex", "", None, 140_000, heavy),
        ("codex", "", Some(272_000), 163_199, None), ("codex", "", Some(272_000), 163_200, heavy),
        ("agy", "", None, 399_999, None), ("agy", "", None, 400_000, heavy),
    ] {
        assert_eq!(due(&row(cli, 6, Some(tokens)), model, window, 0), want, "{cli} {model} {tokens}");
    }
    // Ngưỡng tự đặt: lấy số nhỏ hơn giữa cài đặt và 85% cửa sổ.
    for (cli, model, window, setting, limit) in [
        ("claude", "opus", None, 100_000, 100_000), ("claude", "opus", None, 1_000_000, 170_000),
        ("claude", "sonnet[1m]", None, 600_000, 600_000), ("agy", "", None, 1_000_000, 850_000),
        ("codex", "", Some(272_000), 200_000, 200_000), ("codex", "", Some(272_000), 500_000, 231_200), ("codex", "", None, 500_000, 170_000),
    ] {
        let at = |tokens| due(&row(cli, 6, Some(tokens)), model, window, setting);
        assert_eq!((at(limit - 1), at(limit)), (None, heavy), "{cli} {model} {setting}");
    }
    for (n, tokens, want) in [(40, None, turns), (39, None, None), (90, Some(1_000), None), (5, Some(900_000), None)] {
        assert_eq!(due(&row("agy", n, tokens), "", None, 0), want, "{n} lượt");
    }
    assert_eq!(due(&CliSessionRow { created_by_app: false, ..row("agy", 90, Some(900_000)) }, "", None, 0), None);
}

#[test]
fn codex_window_is_read_from_the_session_file() {
    let dir = std::env::temp_dir().join(format!("cascade_codex_win_{}", std::process::id()));
    fs::create_dir_all(dir.join("2026/12/29")).unwrap();
    let lines = "{\"payload\":{\"type\":\"task_started\",\"model_context_window\":100}}\n{\"payload\":{\"info\":{\"model_context_window\":272000}}}\n{\"payload\":{\"info\":null}}\n";
    fs::write(dir.join("2026/12/29/rollout-x-abc.jsonl"), lines).unwrap();
    assert_eq!((scan::codex_window(&dir, "abc"), scan::codex_window(&dir, "khác")), (Some(272_000), None));
    fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn heavy_session_restarts_in_the_same_chat() {
    let r = rig(300_000).await;
    let prompt = r.say("HOI-MOI").await;
    assert!(["Cross-CLI Handoff", "HOI-1", "HOI-6", "DAP-6"].iter().all(|s| prompt.contains(s)), "phải có cầu nối: {prompt}");
    let s = r.session().await;
    assert_eq!((s.native_id.as_str(), s.turn_count, s.ctx_tokens, s.last_message_seq), ("cl-moi", 1, None, Some(14)));
    assert!(s.est_bytes < 999, "đếm lại từ đầu: {}", s.est_bytes);
    let seg = r.segments().await;
    let pick = |s: &Value| json!([s["start_seq"], s["end_seq"], s["cli"], s["reason"], s["title"]]);
    assert_eq!(seg.iter().map(pick).collect::<Vec<_>>(), [json!([1, 12, "claude", "first", "HOI-1"]), json!([13, null, "claude", "heavy", "HOI-MOI"])]);
    assert!(seg[0]["id"].is_i64() && seg[0]["ended_at"].is_i64() && seg[0]["started_at"].is_i64() && seg[0].get("meta_json").is_some());
    let closed: String = r.app.db.run(|c| Ok(c.query_row("SELECT native_id FROM thread_segments WHERE end_seq = 12", [], |r| r.get(0)).unwrap())).await.unwrap();
    assert_eq!(closed, "cl-cu", "chặng đóng giữ mã phiên bị thay");
}

#[tokio::test]
async fn light_session_is_resumed() {
    let r = rig(50_000).await;
    assert!(!r.say("HOI-MOI").await.contains("Handoff"));
    assert_eq!((r.session().await.native_id.as_str(), r.session().await.turn_count, r.segments().await.len()), ("cl-cu", 7, 1));
}

#[tokio::test]
async fn rate_limit_before_the_new_id_keeps_the_old_session() {
    let r = rig(300_000).await;
    r.limit_once();
    assert!(r.say("HET-LUOT").await.contains("Cross-CLI Handoff"));
    let s = r.session().await;
    assert_eq!((s.native_id.as_str(), s.turn_count, s.est_bytes, s.ctx_tokens, s.last_message_seq), ("cl-cu", 6, 999, Some(300_000), Some(12)));
    assert_eq!((s.ctx_hash.as_deref(), r.segments().await.len()), (Some("h"), 1));
    // Lượt trước lỗi nên lượt kế nối lại phiên cũ; xong trọn vẹn rồi mới làm mới.
    assert!(!r.say("LAM-LAI").await.contains("Cross-CLI Handoff"));
    assert_eq!(r.session().await.native_id, "cl-cu");
    assert!(r.say("TIEP").await.contains("Cross-CLI Handoff"));
    assert_eq!((r.session().await.native_id.as_str(), r.segments().await.len()), ("cl-moi", 2));
}

#[tokio::test]
async fn dispatch_into_a_role_chat_rotates_too() {
    let r = rig(300_000).await;
    let body = json!({ "cli": "claude", "role": "dev-backend", "prompt": "VIEC-GIAO", "model": "sonnet", "workspace_id": "ws" });
    let (code, out) = r.post("/internal/delegate", body).await;
    assert_eq!((code, &out["target_thread_id"]), (StatusCode::OK, &json!("t")), "{out}");
    assert!(r.prompt().contains("Cross-CLI Handoff") && r.prompt().contains("VIEC-GIAO"));
    let seg = r.segments().await;
    assert_eq!((r.session().await.native_id.as_str(), seg.len(), &seg[1]["reason"]), ("cl-moi", 2, &json!("heavy")));
}

async fn rotation(r: &Rig, seq: i64, strict: bool) -> Option<Rotation> {
    let (t, mut sessions) = r.app.db.run(|c| Ok((thread_repo::get_thread(c, "t")?.unwrap(), list_cli_sessions(c, "t")?))).await.unwrap();
    let got = apply(&r.app.db, (&r.cfg, &ContextGuardConfig::default()), &t, ("claude", "sonnet"), seq, strict, &mut sessions).await;
    assert_eq!(sessions.is_empty(), got.is_some());
    got
}

#[tokio::test]
async fn unsafe_moments_never_rotate() {
    let r = rig(300_000).await;
    assert_eq!(rotation(&r, 13, false).await, Some(Rotation { reason: "heavy", old_native_id: "cl-cu".into() }));
    assert_eq!(rotation(&r, 13, true).await, None, "lượt chỉ đọc");
    for (reply, status) in [("dở", "cancelled"), ("", "failed"), ("[CASCADE_QUESTION]{}[/CASCADE_QUESTION]", "complete")] {
        let seq = r.app.db.run(move |c| Ok(turn(c, "hỏi", reply, status))).await.unwrap();
        assert_eq!(rotation(&r, seq + 2, false).await, None, "{status} {reply}");
    }
    assert!(rotation(&r, 13, false).await.is_some(), "chỉ xét lượt ngay trước");
    for sql in ["UPDATE thread_cli_sessions SET created_by_app = 0", "UPDATE thread_cli_sessions SET created_by_app = 1, turn_count = 5",
        "UPDATE threads SET kind = 'team_ping'; UPDATE thread_cli_sessions SET turn_count = 6"] {
        r.app.db.run(move |c| { c.execute_batch(sql).unwrap(); Ok(()) }).await.unwrap();
        assert_eq!(rotation(&r, 13, false).await, None, "{sql}");
    }
}

#[tokio::test]
async fn segments_are_capped_and_rollover_is_gone() {
    let r = rig(1).await;
    r.app.db.run(|c| (13..73).try_for_each(|seq| segments::rotate(c, "t", seq, "thử", unix_now()))).await.unwrap();
    let seg = r.segments().await;
    assert_eq!((seg.len(), &seg[0]["start_seq"], &seg[49]["start_seq"]), (50, &json!(23), &json!(72)));
    let (code, out) = r.post("/api/threads/t/rollover", json!({ "prepare": true })).await;
    assert_eq!(code, StatusCode::GONE);
    assert_eq!(out["error"]["message"], "Tính năng Wrap-up tạo chat mới đã được thay bằng tự động làm mới ngữ cảnh trong cùng chat.");
}
