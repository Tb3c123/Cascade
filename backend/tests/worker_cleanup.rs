use cascade_server::db::{schema, worker_cleanup::{cleanup_stuck_workers, format_workers_block}};
use rusqlite::{params, Connection};
use serde_json::{json, Value};

fn content(conn: &Connection, id: &str) -> String {
    conn.query_row("SELECT content FROM messages WHERE id = ?1", [id], |r| r.get(0)).unwrap()
}

#[test]
fn closes_running_workers_of_finished_messages_only() {
    let conn = Connection::open_in_memory().unwrap();
    schema::init_schema(&conn).unwrap();
    conn.execute("INSERT INTO threads (id, title, created_at, updated_at) VALUES ('t', 't', 1, 1)", []).unwrap();
    let workers = json!([
        {"worker_id": "w-1", "status": "running", "text": ""},
        {"worker_id": "w-2", "status": "done", "text": "xong"},
        {"worker_id": "w-3", "status": "running", "text": "dở dang"},
    ]);
    let body = format!("Trả lời\n[CASCADE_WORKERS]{workers}[/CASCADE_WORKERS]\n[CASCADE_NO_REPORT]{{}}[/CASCADE_NO_REPORT]");
    for (seq, id, status) in [(1, "xong", "complete"), (2, "chay", "streaming")] {
        conn.execute(
            "INSERT INTO messages (id, thread_id, seq, run_id, role, content, status, created_at)
             VALUES (?1, 't', ?2, ?1, 'assistant', ?3, ?4, 1)",
            params![id, seq, body, status],
        )
        .unwrap();
    }
    assert_eq!(cleanup_stuck_workers(&conn).unwrap(), 1);
    assert_eq!(content(&conn, "chay"), body, "tin đang chạy không bị đụng vào");
    let after = content(&conn, "xong");
    assert!(after.starts_with("Trả lời\n") && after.ends_with("[CASCADE_NO_REPORT]{}[/CASCADE_NO_REPORT]"));
    let raw = after.split("[CASCADE_WORKERS]").nth(1).unwrap().split("[/CASCADE_WORKERS]").next().unwrap();
    let list: Vec<Value> = serde_json::from_str(raw).unwrap();
    assert_eq!(list[0]["status"], "cancelled");
    assert_eq!(list[0]["text"], "Phiên chính đã kết thúc trước khi worker báo về.");
    assert_eq!(list[1], json!({"worker_id": "w-2", "status": "done", "text": "xong"}));
    assert_eq!((&list[2]["status"], &list[2]["text"]), (&json!("cancelled"), &json!("dở dang")));
    assert_eq!(cleanup_stuck_workers(&conn).unwrap(), 0, "chạy lại không sửa thêm");
}

#[test]
fn tags_inside_worker_text_do_not_break_the_block() {
    let text = "xem [CASCADE_WORKERS][] rồi [/CASCADE_WORKERS] hết";
    let workers = vec![json!({"worker_id": "w-1", "status": "running", "text": text})];
    let block = format_workers_block(&workers);
    assert_eq!(block.matches("[/CASCADE_WORKERS]").count(), 1);
    assert_eq!(block.matches("[CASCADE_WORKERS]").count(), 1);
    let parse = |s: &str| -> Vec<Value> {
        let raw = s.split("[CASCADE_WORKERS]").nth(1).unwrap().split("[/CASCADE_WORKERS]").next().unwrap();
        serde_json::from_str(raw).unwrap()
    };
    assert_eq!(parse(&block), workers);

    let conn = Connection::open_in_memory().unwrap();
    schema::init_schema(&conn).unwrap();
    conn.execute("INSERT INTO threads (id, title, created_at, updated_at) VALUES ('t', 't', 1, 1)", []).unwrap();
    conn.execute(
        "INSERT INTO messages (id, thread_id, seq, run_id, role, content, status, created_at)
         VALUES ('m', 't', 1, 'm', 'assistant', ?1, 'complete', 1)",
        [format!("Đầu\n{block}\nCuối")],
    )
    .unwrap();
    assert_eq!(cleanup_stuck_workers(&conn).unwrap(), 1);
    let after = content(&conn, "m");
    assert!(after.starts_with("Đầu\n") && after.ends_with("\nCuối"));
    assert_eq!((&parse(&after)[0]["status"], &parse(&after)[0]["text"]), (&json!("cancelled"), &json!(text)));
}
