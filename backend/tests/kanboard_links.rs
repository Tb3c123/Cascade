mod common;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::db::{schema::init_schema, thread_repo};
use common::{new_test_app, send, setup_active_session};
use serde_json::{json, Value};

#[test]
fn migrates_old_threads_table_with_kanboard_columns() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE threads(id TEXT PRIMARY KEY, updated_at INTEGER); INSERT INTO threads VALUES ('old', 1);").unwrap();
    init_schema(&conn).unwrap();
    init_schema(&conn).unwrap();
    let row: (Option<i64>, Option<i64>) = conn
        .query_row("SELECT kanboard_task_id, kanboard_project_id FROM threads WHERE id = 'old'", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(row, (None, None));
}

#[tokio::test]
async fn created_thread_keeps_link_and_board_lists_it() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let create = |body: Value| {
        Request::post("/api/threads")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &cookie)
            .header("x-csrf-token", &csrf)
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    let get = |uri: String| Request::get(uri).header(header::COOKIE, &cookie).body(Body::empty()).unwrap();
    let link = |title: &str, task: i64, project: i64| {
        json!({ "title": title, "preferred_cli": "claude", "kanboard_task_id": task, "kanboard_project_id": project })
    };
    let (st, _, linked) = send(&app.router, create(link("Gắn thẻ", 42, 6))).await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!((&linked["kanboard_task_id"], &linked["kanboard_project_id"]), (&json!(42), &json!(6)));
    send(&app.router, create(link("Project khác", 42, 7))).await;
    send(&app.router, create(json!({ "title": "Không gắn" }))).await;

    let tid = linked["id"].as_str().unwrap().to_string();
    let (_, _, detail) = send(&app.router, get(format!("/api/threads/{tid}"))).await;
    assert_eq!(detail["thread"]["kanboard_task_id"], 42);
    let rows = app.db.run(|c| thread_repo::list_by_kanboard_project(c, 6)).await.unwrap();
    assert_eq!(rows.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), [tid.as_str()]);

    let (st, _, board) = send(&app.router, get("/api/kanboard/tasks?project_id=6".into())).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(board["linked_threads"], json!({ "42": [{
        "id": tid, "title": "Gắn thẻ", "preferred_cli": "claude",
        "updated_at": linked["updated_at"], "has_active_run": false,
    }] }));

    let running = tid.clone();
    app.db
        .run(move |c| {
            c.execute(
                "INSERT INTO messages (id, thread_id, seq, run_id, role, content, status, created_at)
                 VALUES ('m1', ?1, 1, 'r1', 'assistant', '', 'streaming', 1)",
                [running],
            )
            .unwrap();
            Ok(())
        })
        .await
        .unwrap();
    let (_, _, board) = send(&app.router, get("/api/kanboard/tasks?project_id=6".into())).await;
    assert_eq!(board["linked_threads"]["42"][0]["has_active_run"], true);
}
