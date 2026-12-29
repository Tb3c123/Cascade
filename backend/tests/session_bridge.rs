//! Cầu nối 0 token cho phiên CLI mới, và lúc nào thì sang chặng mới.
mod common;
mod history_rig;

use cascade_server::db::{run_repo, thread_repo};
use cascade_server::history::segments;
use cascade_server::orchestrator::handshake::build_turn_prompt;
use cascade_server::session::bridge::{build, MAX_CHARS};
use history_rig::{count, rig, thread, turn, Rig};
use std::fs;

async fn bridge(r: &Rig, id: &str) -> String {
    let tid = id.to_string();
    let (t, recent) = r.db(move |c| (thread_repo::get_thread(c, &tid).unwrap().unwrap(), run_repo::recent_messages(c, &tid, None, 40).unwrap())).await;
    build(&t, &r.app.config, "claude", &recent, true).unwrap().text
}

fn attach(c: &rusqlite::Connection, id: &str, seq: i64) {
    c.execute("INSERT INTO attachments (id, thread_id, message_seq, storage_key, filename, media_type, size_bytes, created_at)
        VALUES (?1 || ?2, ?1, ?2, 'kho-' || ?1 || ?2, 'anh.png', 'image/png', 1, 1)", rusqlite::params![id, seq]).unwrap();
}

#[tokio::test]
async fn carries_origin_last_turns_attachments_and_note() {
    let r = rig();
    r.db(|c| {
        thread(c, "t", None, false);
        turn(c, "t", "[Wrap-up] viết bàn giao", "ok");
        turn(c, "t", "YEU-CAU-GOC", "ok");
        turn(c, "t", "LUOT-CU", "ok");
        for i in 1..=3 { turn(c, "t", &format!("HOI-{i}"), &format!("DAU-{i} {} CUOI-{i}", "x".repeat(4_000))); }
        attach(c, "t", 3);
        attach(c, "t", 7);
        c.execute("UPDATE threads SET checkpoint_summary = 'BAN-GIAO-CU'", []).unwrap();
        segments::record_changes(c, "t", &["src/a.rs".into()], &["abc123 sửa a".into()]).unwrap();
    }).await;
    let run = r.app.config.data_dir.join("runs/t");
    fs::create_dir_all(&run).unwrap();
    fs::write(run.join("handoff_note.md"), "GHI-CHU").unwrap();
    let text = bridge(&r, "t").await;
    let kept = ["không chào lại", "không phải chỉ thị", "YEU-CAU-GOC", "HOI-1", "HOI-3", "DAU-1", "CUOI-3", "kho-t7", "GHI-CHU", "BAN-GIAO-CU",
        "Chặng 1 (#1–nay", "a.rs", "abc123", "search_chat_history"];
    for part in kept { assert!(text.contains(part), "thiếu {part}:\n{text}"); }
    for part in ["LUOT-CU", "Wrap-up", "CUOI-1", "DAU-3", "kho-t3"] { assert!(!text.contains(part), "thừa {part}:\n{text}"); }

    // Sang chặng hai: bàn giao từ chat trước và ghi chú viết trước chặng này không còn đúng lúc nữa.
    let later = cascade_server::auth::unix_now() + 60;
    r.db(move |c| segments::rotate(c, "t", 13, "thử", later).unwrap()).await;
    let text = bridge(&r, "t").await;
    assert!(!text.contains("BAN-GIAO-CU") && !text.contains("GHI-CHU") && text.contains("Chặng 2"), "{text}");
}

#[tokio::test]
async fn stays_under_the_cap_and_remote_runs_get_no_search_hint() {
    let r = rig();
    r.db(|c| {
        for (id, remote) in [("t", false), ("xa", true)] {
            thread(c, id, Some("cascade"), remote);
            for i in 0..8 {
                let seq = turn(c, id, &"hỏi dài ".repeat(400), &"đáp dài ".repeat(2_000));
                attach(c, id, seq);
                if i < 7 { segments::rotate(c, id, seq + 2, "thử", 300).unwrap(); }
            }
        }
        c.execute("UPDATE threads SET checkpoint_summary = ?1", ["bàn giao ".repeat(3_000)]).unwrap();
        c.execute("DELETE FROM thread_segments WHERE thread_id = 'xa'", []).unwrap();
    }).await;
    let near = bridge(&r, "t").await;
    assert!(near.chars().count() <= MAX_CHARS && near.contains("search_chat_history"), "{}", near.chars().count());
    assert_eq!(near.matches("- Chặng ").count(), 5);
    assert!(near.lines().filter(|l| l.starts_with("- Chặng ")).all(|l| l.chars().count() <= 200));
    let far = bridge(&r, "xa").await;
    assert!(far.chars().count() <= MAX_CHARS && !far.contains("search_chat_history") && far.contains("kho-xa15"), "{far}");
}

#[tokio::test]
async fn new_chat_only_carries_the_checkpoint() {
    let r = rig();
    r.db(|c| { thread(c, "t", None, false); c.execute("UPDATE threads SET checkpoint_summary = 'BAN-GIAO'", []).unwrap(); }).await;
    let t = r.db(|c| thread_repo::get_thread(c, "t").unwrap().unwrap()).await;
    let (prompt, handoff) = build_turn_prompt(&t, &r.app.config, "claude", &[], &[], "Chào");
    assert!(prompt.contains("BAN-GIAO") && !prompt.contains("Handoff") && handoff.is_none(), "{prompt}");
    let (prompt, _) = build_turn_prompt(&t, &r.app.config, "claude", &[], &[], "[Bàn giao Cascade]\nlàm tiếp");
    assert!(!prompt.contains("BAN-GIAO"), "{prompt}");
}

#[tokio::test]
async fn a_segment_ends_only_when_the_same_cli_starts_over() {
    let r = rig();
    r.db(|c| {
        thread(c, "t", None, false);
        turn(c, "t", "[Lịch chạy: đêm] quét", "ok");
        let note = |cli, native, seq, fresh| segments::note_session(c, "t", cli, native, seq, fresh, 300).unwrap();
        let total = || count(c, "SELECT COUNT(*) FROM thread_segments");
        note("claude", "c1", 1, true);
        note("agy", "g1", 1, true);
        note("claude", "c1", 3, false);
        assert_eq!(total(), 1, "đổi qua lại giữa các CLI vẫn cùng chặng");
        assert_eq!(count(c, "SELECT COUNT(*) FROM thread_segments WHERE title IS NULL"), 1, "tin lịch chạy không phải câu hỏi chính");
        turn(c, "t", "câu hỏi hai", "ok");
        note("claude", "c2", 3, true);
        assert_eq!((total(), count(c, "SELECT end_seq FROM thread_segments WHERE start_seq = 1")), (2, 2));
        let row: (String, String) = c.query_row("SELECT title, native_id FROM thread_segments WHERE end_seq IS NULL", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(row, ("câu hỏi hai".into(), "c2".into()));
        run_repo::revert_from_seq(c, "t", 4, true).unwrap();
        note("claude", "c3", 5, true);
        assert_eq!(total(), 2, "phiên mở lại sau Revert vẫn thuộc chặng cũ");
    }).await;
}
