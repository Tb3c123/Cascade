mod common;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::api::build_router;
use cascade_server::api::integrations::crew_bridge::{on_delegate_finish, on_delegate_progress, on_delegate_start};
use cascade_server::db::crew_repo::{self, CrewSnapshot, PlanInput};
use cascade_server::db::{worker_cleanup, Db};
use cascade_server::state::AppState;
use common::{new_test_app, send};
use serde_json::{json, Value};
use std::{fs, os::unix::fs::PermissionsExt};

const FAKE_CLAUDE: &str = r#"#!/bin/sh
echo '{"type":"stream_event","event":{"delta":{"thinking":"Đang đọc mã"}}}'
echo '{"type":"stream_event","event":{"delta":{"text":"Đã sửa xong API"}}}'
"#;

async fn propose(db: &Db, thread: &'static str) {
    db.run(move |c| {
        c.execute("INSERT INTO threads (id, title, created_at, updated_at) VALUES (?1, 'L', 1, 1)", [thread]).unwrap();
        let plan: PlanInput = serde_json::from_value(json!({ "title": "API",
            "members": [{ "name": "Marcus", "role": "dev-backend", "cli": "claude" }] })).unwrap();
        crew_repo::propose(c, thread, plan, cascade_server::auth::unix_now())
    }).await.unwrap();
}

async fn approve(db: &Db, thread: &'static str) {
    let sid = snap(db, thread).await.session.id;
    db.run(move |c| crew_repo::set_status(c, thread, &sid, "active", 2)).await.unwrap();
}

async fn snap(db: &Db, thread: &'static str) -> CrewSnapshot {
    db.run(move |c| crew_repo::get_latest(c, thread)).await.unwrap().unwrap()
}

fn log(s: &CrewSnapshot) -> Vec<(&str, &str, &str)> {
    s.messages.iter().map(|m| (m.kind.as_str(), m.from_name.as_str(), m.to_name.as_str())).collect()
}

const PAIR: [(&str, &str, &str); 2] = [("assign", "Arthur", "Marcus"), ("handoff", "Marcus", "Arthur")];

#[tokio::test]
async fn bridge_moves_seat_from_standby_to_working_to_done() {
    let app = new_test_app();
    propose(&app.db, "t").await;
    let st = AppState::new(app.config.clone(), app.db.clone());
    assert!(on_delegate_start(&st, "", "backend", "claude", "x").await.is_none());
    assert!(on_delegate_start(&st, "t", "backend", "claude", "x").await.is_none(), "chưa duyệt");
    let s = snap(&app.db, "t").await;
    assert_eq!((s.session.status.as_str(), s.members[0].state.as_str(), s.messages.len()), ("proposed", "standby", 0));
    approve(&app.db, "t").await;

    let prompt = format!("Sửa API\n{}", "ộ".repeat(600));
    let (sid, name) = on_delegate_start(&st, "t", "Backend", "codex", &prompt).await.unwrap();
    let s = snap(&app.db, "t").await;
    assert_eq!((s.session.status.as_str(), s.members[0].state.as_str()), ("active", "working"));
    assert_eq!((name.as_str(), s.members[0].thinking_summary.as_str()), ("Marcus", "Sửa API"));
    assert_eq!(s.messages[0].content.chars().count(), 300);

    on_delegate_progress(&st, &sid, &name, "[tool: edit_file]\n  stream.rs").await;
    assert_eq!(snap(&app.db, "t").await.members[0].thinking_summary, "[tool: edit_file] stream.rs");

    on_delegate_finish(&st, &sid, &name, "done", "37/37 test đạt").await;
    let s = snap(&app.db, "t").await;
    assert_eq!((s.members[0].state.as_str(), s.members[0].thinking_summary.as_str()), ("done", "37/37 test đạt"));
    assert_eq!(log(&s), PAIR);

    on_delegate_finish(&st, &sid, &name, "cancelled", "").await;
    assert_eq!(snap(&app.db, "t").await.members[0].state, "standby");

    // Khởi động lại máy chủ: ghế kẹt `working` về `standby`.
    on_delegate_start(&st, "t", "backend", "claude", "x").await.unwrap();
    assert_eq!(app.db.run(worker_cleanup::reset_working_seats).await.unwrap(), 1);
    assert_eq!(snap(&app.db, "t").await.members[0].state, "standby");
}

#[tokio::test]
async fn delegate_endpoint_syncs_crew_on_both_paths() {
    let app = new_test_app();
    let bin = app.root.join("claude-gia");
    fs::write(&bin, FAKE_CLAUDE).unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    let mut cfg = app.config.clone();
    cfg.claude_bin = bin.to_string_lossy().into_owned();
    propose(&app.db, "worker").await;
    propose(&app.db, "goc").await;
    approve(&app.db, "worker").await;
    approve(&app.db, "goc").await;
    app.db.run(|c| Ok(c.execute_batch("INSERT INTO threads (id, title, workspace_id, agent_role, created_at, updated_at)
        VALUES ('dich', 'BE', 'ws', 'dev-backend', 1, 1)").unwrap())).await.unwrap();
    let st = AppState::new(cfg, app.db.clone());
    let (token, router) = (st.internal_token.clone(), build_router(st));
    for (thread, ws) in [("worker", ""), ("goc", "ws")] {
        let body = json!({ "cli": "claude", "role": "dev-backend", "prompt": "Sửa API", "model": "sonnet",
            "thread_id": thread, "workspace_id": ws });
        let req = Request::post("/internal/delegate").header(header::CONTENT_TYPE, "application/json")
            .header("x-internal-token", &token).body(Body::from(body.to_string())).unwrap();
        let (code, _, out) = send(&router, req).await;
        assert_eq!((code, &out["ok"]), (StatusCode::OK, &json!(true)), "{out}");
        assert_eq!(out.get("target_thread_id").and_then(Value::as_str), (!ws.is_empty()).then_some("dich"));
        let s = snap(&app.db, thread).await;
        assert_eq!((s.session.status.as_str(), s.members[0].state.as_str()), ("active", "done"));
        assert_eq!(s.members[0].thinking_summary, "Đã sửa xong API");
        assert_eq!(log(&s), PAIR);
    }
}

#[tokio::test]
async fn work_messages_wait_for_approval_and_never_activate_the_session() {
    let app = new_test_app();
    propose(&app.db, "t").await;
    let st = AppState::new(app.config.clone(), app.db.clone());
    let (token, router) = (st.internal_token.clone(), build_router(st));
    let send_kind = |kind: &str| {
        let body = json!({ "thread_id": "t", "from_name": "Arthur", "to_name": "Marcus", "kind": kind, "content": "Làm API" });
        Request::post("/internal/crew/send").header(header::CONTENT_TYPE, "application/json")
            .header("x-internal-token", &token).body(Body::from(body.to_string())).unwrap()
    };
    for kind in ["assign", "thinking", "handoff"] {
        assert_eq!(send(&router, send_kind(kind)).await.0, StatusCode::CONFLICT, "{kind}");
    }
    let s = snap(&app.db, "t").await;
    assert_eq!((s.session.status.as_str(), s.messages.len()), ("proposed", 0));
    approve(&app.db, "t").await;
    assert_eq!(send(&router, send_kind("assign")).await.0, StatusCode::OK);
}
