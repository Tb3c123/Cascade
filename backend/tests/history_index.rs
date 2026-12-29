//! Chỉ mục FTS5 tiếng Việt, backfill, và việc dọn sạch khi Revert hoặc xóa chat.
mod common;
mod history_rig;

use cascade_server::db::{run_repo::revert_from_seq, thread_repo};
use cascade_server::history::{backfill, segments};
use history_rig::{count, rig, thread, turn};
use serde_json::json;

const DOCS: &str = "SELECT COUNT(*) FROM message_docs";
const FTS: &str = "SELECT COUNT(*) FROM message_fts WHERE message_fts MATCH '\"duong\"'";

#[tokio::test]
async fn vietnamese_and_identifiers_are_found_without_accents() {
    let r = rig();
    r.db(|c| {
        thread(c, "t", None, false);
        turn(c, "t", "Con ĐƯỜNG về nhà", "[CASCADE_THINKING]bimat[/CASCADE_THINKING]Sửa buildTurnPrompt trong src/db/run_repo.rs");
        turn(c, "t", "Nhà có đường", "xong\n[CASCADE_NO_REPORT]{\"commits\":1}[/CASCADE_NO_REPORT]");
    }).await;
    let find = |q: &str| r.refs(json!({ "thread_id": "t", "query": q }));
    for q in ["duong", "đường", "Đu\u{31b}o\u{31b}\u{300}ng"] { assert_eq!(find(q).await.len(), 2, "{q}"); }
    assert_eq!(find("đường về").await, ["t#1"], "cụm từ và đủ mọi từ");
    assert_eq!(find("về đường").await, ["t#1"], "đảo thứ tự vẫn khớp nhờ AND");
    assert_eq!(find("đường zzz").await.len(), 2, "không đủ từ thì lùi về OR");
    for q in ["turn prompt", "build_turn_prompt", "run_repo.rs", "runRepo"] { assert_eq!(find(q).await, ["t#2"], "{q}"); }
    for q in ["bimat", "CASCADE_NO_REPORT", "commits"] { assert!(find(q).await.is_empty(), "{q}"); }
    for q in ["\"đường", "đường\" OR body:*", "NEAR(đường", "-đường ^(", "đường*"] { assert!(!find(q).await.is_empty(), "{q}"); }
}

#[tokio::test]
async fn revert_and_delete_leave_nothing_behind() {
    let r = rig();
    r.db(|c| {
        thread(c, "t", None, false);
        for i in 0..4 { turn(c, "t", &format!("đường {i}"), "ok"); }
        segments::rotate(c, "t", 5, "thử", 300).unwrap();
        turn(c, "t", "đường 4", "ok");
        assert_eq!((count(c, DOCS), count(c, FTS)), (10, 5));

        assert_eq!(revert_from_seq(c, "t", 3, true).unwrap().0, 8);
        assert_eq!((count(c, DOCS), count(c, FTS)), (2, 1));
        let open: (i64, Option<i64>, Option<i64>, String) = c.query_row("SELECT start_seq, end_seq, ended_at, title FROM thread_segments", [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap();
        assert_eq!(open, (1, None, None, "đường 0".into()), "chặng sau bị xóa, chặng chứa mốc được mở lại");
        assert_eq!(turn(c, "t", "đường mới", "ok"), 3, "seq dùng lại không đụng chỉ mục cũ");
        assert_eq!((count(c, DOCS), count(c, FTS)), (4, 2));

        thread_repo::delete_thread(c, "t").unwrap();
        assert_eq!((count(c, DOCS), count(c, FTS), count(c, "SELECT COUNT(*) FROM thread_segments")), (0, 0, 0));
    }).await;
}

#[tokio::test]
async fn a_failed_revert_changes_nothing() {
    let r = rig();
    r.db(|c| {
        thread(c, "t", None, false);
        for i in 0..2 { turn(c, "t", &format!("đường {i}"), "ok"); }
        c.execute_batch("CREATE TRIGGER chan BEFORE UPDATE ON thread_segments BEGIN SELECT RAISE(ABORT, 'chặn'); END;").unwrap();
        assert!(revert_from_seq(c, "t", 3, true).is_err());
        assert_eq!((count(c, "SELECT COUNT(*) FROM messages"), count(c, DOCS), count(c, FTS)), (4, 4, 2));
    }).await;
}

#[tokio::test]
async fn backfill_indexes_old_messages_newest_first() {
    let r = rig();
    r.db(|c| {
        thread(c, "t", None, false);
        for seq in 1..=250 {
            let status = if seq == 250 { "streaming" } else { "complete" };
            c.execute("INSERT INTO messages (id, thread_id, seq, run_id, role, content, status, created_at)
                VALUES ('m' || ?1, 't', ?1, 'r', 'assistant', 'đường ' || ?1, ?2, 1)", rusqlite::params![seq, status]).unwrap();
        }
        let (done, next) = backfill::batch(c, i64::MAX).unwrap();
        assert_eq!((done, count(c, "SELECT MIN(seq) FROM message_docs"), next.is_some()), (100, 150, true));
    }).await;
    assert_eq!(backfill::run(&r.app.db).await.unwrap(), 149);
    assert_eq!(backfill::run(&r.app.db).await.unwrap(), 0, "chạy lại không làm gì");
    assert_eq!(r.db(|c| (count(c, DOCS), count(c, FTS))).await, (249, 249), "tin đang chạy chưa vào chỉ mục");
}
