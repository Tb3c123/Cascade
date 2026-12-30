//! 0.47.2: chọn phòng khi tạo Thread và chuyển Thread Factory cũ sang đúng phòng.
mod common;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::db::schema::init_schema;
use common::{new_test_app, send, setup_active_session};
use serde_json::{json, Value};

#[tokio::test]
async fn create_thread_accepts_only_known_workflows() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let create = |workflow: Value| {
        let mut body = json!({ "title": "Phòng", "preferred_cli": "claude" });
        if !workflow.is_null() { body["workflow"] = workflow; }
        Request::post("/api/threads")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &cookie)
            .header("x-csrf-token", &csrf)
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    for (input, want) in [(Value::Null, "chat"), (json!("chat"), "chat"), (json!("factory"), "factory")] {
        let (code, _, thread) = send(&app.router, create(input)).await;
        assert_eq!((code, &thread["workflow"]), (StatusCode::CREATED, &json!(want)), "{thread}");
        let id = thread["id"].as_str().unwrap().to_string();
        let stored: String = app.db.run(move |c| {
            Ok(c.query_row("SELECT workflow FROM threads WHERE id = ?1", [id], |r| r.get(0)).unwrap())
        }).await.unwrap();
        assert_eq!(stored, want);
    }
    for bad in ["other", ""] {
        let (code, _, out) = send(&app.router, create(json!(bad))).await;
        assert_eq!(code, StatusCode::BAD_REQUEST, "{out}");
        assert!(out.to_string().contains("workflow không hợp lệ"), "{out}");
    }
}

#[test]
fn migration_moves_only_threads_that_ran_factory() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    init_schema(&conn).unwrap();
    for id in ["ran", "plain", "proposed", "dropped", "stopped", "crew"] {
        conn.execute("INSERT INTO threads (id, title, created_at, updated_at) VALUES (?1, ?1, 1, 1)", [id]).unwrap();
    }
    // `stopped`: bị bỏ sau khi đã có bước chạy; `dropped`: đề xuất bị bỏ khi chưa chạy.
    for (thread, mode, status) in [("ran", "factory", "done"), ("proposed", "factory", "proposed"),
        ("dropped", "factory", "cancelled"), ("stopped", "factory", "cancelled"), ("crew", "crew", "done")] {
        conn.execute(
            "INSERT INTO crew_sessions (id, thread_id, title, mode, status, created_at, updated_at)
             VALUES (?1, ?1, 't', ?2, ?3, 1, 1)",
            [thread, mode, status],
        ).unwrap();
    }
    conn.execute(
        "INSERT INTO crew_steps (id, session_id, seq, stage, role, started_at) VALUES ('s1', 'stopped', 1, 'dev', 'dev', 1)",
        [],
    ).unwrap();
    init_schema(&conn).unwrap();
    init_schema(&conn).unwrap();
    let mut stmt = conn.prepare("SELECT id FROM threads WHERE workflow = 'factory' ORDER BY id").unwrap();
    let moved: Vec<String> = stmt.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    assert_eq!(moved, ["ran", "stopped"]);
}
