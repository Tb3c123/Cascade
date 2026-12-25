mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use common::{new_test_app, send, setup_active_session};
use rusqlite::params;
use serde_json::json;

#[tokio::test]
async fn default_list_returns_latest_messages_when_thread_exceeds_100() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let create = Request::post("/api/threads")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "title": "[Wedding] Lead" }).to_string()))
        .unwrap();
    let (st, _, thr) = send(&app.router, create).await;
    assert_eq!(st, StatusCode::CREATED, "{thr}");
    let tid = thr["id"].as_str().unwrap().to_string();

    let tid_db = tid.clone();
    app.db.run(move |conn| {
        for seq in 1..=108_i64 {
            let role = if seq % 2 == 1 { "user" } else { "assistant" };
            conn.execute(
                "INSERT INTO messages (id, thread_id, seq, run_id, role, cli, content, status, created_at)
                 VALUES (?1, ?2, ?3, 'run_1', ?4, 'agy', ?5, 'complete', ?6)",
                params![format!("msg_{seq}"), tid_db, seq, role, format!("tin {seq}"), 1700000000 + seq],
            ).unwrap();
        }
        Ok(())
    }).await.unwrap();

    // Mở chat mặc định (không cursor) phải trả 100 tin MỚI NHẤT (seq 9..108).
    let req = Request::get(format!("/api/threads/{tid}/messages?limit=100"))
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let (st, _, page) = send(&app.router, req).await;
    assert_eq!(st, StatusCode::OK, "{page}");
    let items = page["items"].as_array().unwrap();
    assert_eq!(items.len(), 100);
    assert_eq!(items.first().unwrap()["seq"], 9);
    assert_eq!(items.last().unwrap()["seq"], 108);
    assert!(page["next_cursor"].is_null());

    // Phân trang tiến theo cursor vẫn hoạt động bình thường.
    let req2 = Request::get(format!("/api/threads/{tid}/messages?cursor=0&limit=50"))
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let (st2, _, page2) = send(&app.router, req2).await;
    assert_eq!(st2, StatusCode::OK, "{page2}");
    let items2 = page2["items"].as_array().unwrap();
    assert_eq!(items2.len(), 50);
    assert_eq!(items2.first().unwrap()["seq"], 1);
    assert_eq!(items2.last().unwrap()["seq"], 50);
    assert_eq!(page2["next_cursor"], 50);
}
