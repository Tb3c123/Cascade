//! 0.40: di trú DB 0.39, danh sách theo phạm vi, ghim đồng bộ và xem trước vòng đời phiên.
mod common;
use axum::{body::Body, http::{header, Request, StatusCode}};
use cascade_server::db::{cli_session_repo, lifecycle_repo, Db};
use cascade_server::session::forward::{self, Turn};
use common::{new_test_app, send, setup_active_session, TestApp};
use serde_json::{json, Value};
use std::{fs, time::{Duration, SystemTime}};

async fn sql(db: &Db, text: String) {
    db.run(move |c| { c.execute_batch(&text).unwrap(); Ok(()) }).await.unwrap();
}

fn add(id: &str, kind: &str, updated: i64) -> String {
    format!("INSERT INTO threads (id,title,kind,created_at,updated_at) VALUES ('{id}','{id}','{kind}',0,{updated});")
}

async fn call(app: &TestApp, auth: &(String, String, Vec<u8>), method: &str, uri: &str, body: Value) -> Value {
    let req = Request::builder().method(method).uri(uri).header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &auth.0).header("x-csrf-token", &auth.1).body(Body::from(body.to_string())).unwrap();
    let (st, _, out) = send(&app.router, req).await;
    assert_eq!(st, StatusCode::OK, "{method} {uri}: {out}");
    out
}

fn ids(v: &Value) -> Vec<&str> { v.as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap()).collect() }

#[test]
fn upgrade_from_039_backfills_once() {
    let app = new_test_app();
    let path = app.root.join("old.db");
    drop(Db::open(&path).unwrap());
    let old = rusqlite::Connection::open(&path).unwrap();
    old.execute_batch("DROP TABLE native_session_lifecycle; DROP TABLE app_meta;
        ALTER TABLE threads DROP COLUMN kind; ALTER TABLE threads DROP COLUMN archived_at;
        ALTER TABLE threads DROP COLUMN pinned_at; ALTER TABLE threads DROP COLUMN pin_changed_at;").unwrap();
    // Câu INSERT kiểu 0.39 (không biết cột mới) cũng là thứ chạy được khi lùi phiên bản.
    let insert = "INSERT INTO threads (id,title,parent_thread_id,created_at,updated_at) VALUES (?1,'t',?2,0,0)";
    for (id, parent) in [("ping", None), ("issue", None), ("next", Some("issue")), ("job", None), ("reused", None), ("mine", None)] {
        old.execute(insert, rusqlite::params![id, parent]).unwrap();
    }
    old.execute_batch("INSERT INTO team_local_runs (run_id,room_ref,thread_id,content_hash,approved_at) VALUES ('pa_1','r','ping','h',0), ('tr_1','r','issue','h',0);
        INSERT INTO schedules (id,title,thread_mode,prompt,created_at,updated_at) VALUES ('s1','a','new','p',0,0), ('s2','b','reuse','p',0,0);
        INSERT INTO schedule_runs (id,schedule_id,thread_id,status,started_at) VALUES ('a','s1','job','success',0), ('b','s2','reused','success',0);").unwrap();
    let kinds = || -> Vec<String> {
        let mut q = old.prepare("SELECT id || '=' || kind FROM threads ORDER BY id").unwrap();
        let rows = q.query_map([], |r| r.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    };
    drop(Db::open(&path).unwrap());
    let want = ["issue=team_issue", "job=schedule", "mine=personal", "next=team_issue", "ping=team_ping", "reused=personal"];
    assert_eq!(kinds(), want);
    old.execute("UPDATE threads SET kind = 'personal' WHERE id = 'ping'", []).unwrap();
    drop(Db::open(&path).unwrap());
    assert!(kinds().contains(&"ping=personal".into()), "khởi động lại không ghi đè sửa tay");
}

#[tokio::test]
async fn scopes_and_synced_pins() {
    let app = new_test_app();
    let auth = setup_active_session(&app.router).await;
    let mut seed = add("p1", "personal", 1) + &add("p2", "personal", 2) + &add("s1", "schedule", 3);
    (0..60).for_each(|i| seed += &add(&format!("team{i}"), "team_ping", 100 + i));
    sql(&app.db, seed).await;
    let pin = |id: &str| format!("/api/threads/{id}/pin");
    for id in ["p1", "team0"] {
        let row = call(&app, &auth, "PUT", &pin(id), json!({ "pinned": true })).await;
        assert!(row["pinned_at"].is_i64() && row["updated_at"].as_i64().unwrap() < 101, "ghim không đổi updated_at: {row}");
    }
    let list = call(&app, &auth, "GET", "/api/threads?limit=2", json!({})).await;
    assert_eq!(ids(&list["items"]), ["s1", "p2"]);
    assert_eq!(ids(&list["pinned"]), ["p1"]);
    assert_eq!(ids(&call(&app, &auth, "GET", "/api/threads", json!({})).await["items"]), ["s1", "p2", "p1"]);
    assert_eq!(ids(&call(&app, &auth, "GET", "/api/threads?scope=team", json!({})).await["pinned"]), ["team0"]);
    assert_eq!(call(&app, &auth, "GET", "/api/threads?scope=all", json!({})).await["pinned"].as_array().unwrap().len(), 2);
    call(&app, &auth, "PUT", &pin("p1"), json!({ "pinned": false })).await;
    let body = json!({ "ids": ["p1", "p2", "không-có"] });
    let first = call(&app, &auth, "POST", "/api/threads/pins/import", body.clone()).await;
    assert_eq!(first, json!({ "imported": 1, "skipped": 2 }), "p1 đã bỏ ghim nên không sống lại");
    assert_eq!(call(&app, &auth, "POST", "/api/threads/pins/import", body).await["imported"], 0);
    assert_eq!(ids(&call(&app, &auth, "GET", "/api/threads", json!({})).await["pinned"]), ["p2"]);
}

#[tokio::test]
async fn lifecycle_preview_classifies_sessions() {
    let app = new_test_app();
    let auth = setup_active_session(&app.router).await;
    let id = |n: u8| format!("{n}{n}{n}{n}{n}{n}{n}{n}-1111-1111-1111-111111111111");
    for (n, cwd) in [(1, "/x/OracleAgent"), (2, "/x/a"), (3, "/x/a"), (4, "/x/a")] {
        let file = app.config.claude_home.join(format!("projects/-p/{}.jsonl", id(n)));
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, format!("{}\n", json!({ "cwd": cwd, "customTitle": "việc" }))).unwrap();
        let old = SystemTime::now() - Duration::from_secs(3600);
        fs::File::options().write(true).open(file).unwrap().set_modified(old).unwrap();
    }
    sql(&app.db, add("ping", "team_ping", 1) + &add("chat", "personal", 2) + &add("manual", "team_ping", 3)).await;
    // 1, 3 do Cascade mở mới; 2 là lượt nối phiên cũ; 4 mở mới rồi bị người dùng gắn tay.
    for (n, thread, fresh) in [(1, "ping", true), (2, "chat", false), (3, "ping", true), (4, "manual", true)] {
        let turn = Turn { thread_id: thread.into(), cli: "claude".into(), seq: 0, fresh, rotated: None };
        forward::bind(&app.db, &turn, id(n)).await;
    }
    let four = id(4);
    app.db.run(move |c| cli_session_repo::attach_cli_session(c, "manual", "claude", &four, false, 1)).await.unwrap();
    sql(&app.db, "UPDATE native_session_lifecycle SET last_used_at = 1000".into()).await;
    let out = call(&app, &auth, "GET", "/api/storage/lifecycle", json!({})).await;
    assert_eq!(out["dry_run"], true);
    assert_eq!(out["summary"], json!({ "protected_oracle": 1, "frozen": 2, "scheduled_cleanup": 1, "active": 0 }));
    let item = |n: u8| out["items"].as_array().unwrap().iter().find(|i| i["native_id"] == id(n)).unwrap().clone();
    assert_eq!(item(1)["status"], "protected_oracle");
    assert_eq!((item(2)["status"].clone(), item(4)["status"].clone()), (json!("frozen"), json!("frozen")));
    assert_eq!((item(3)["status"].clone(), item(3)["delete_after"].clone()), (json!("scheduled"), json!(1600)));
    let rows = app.db.run(lifecycle_repo::all).await.unwrap();
    assert_eq!(rows.len(), 2, "chỉ phiên mở mới và chưa bị gắn tay có dòng");
}
