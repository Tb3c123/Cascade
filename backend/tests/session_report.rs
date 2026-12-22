//! Bộ giao việc báo hội thoại mới: gắn vào chat trống, không ghi đè, chỉ tạo chat khi dự án chưa có.
mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::{api::build_router, db::cli_session_repo::list_cli_sessions, db::ledger_repo, state::AppState};
use common::{new_test_app, send};
use serde_json::{json, Value};

const A: &str = "cccccccc-0000-0000-0000-000000000001";
const B: &str = "cccccccc-0000-0000-0000-000000000002";

async fn report(router: &Router, token: &str, ws: &str, role: &str, id: &str, exclude: &str) -> (StatusCode, Value) {
    let body = json!({ "workspace_id": ws, "role": role, "cli": "agy", "native_id": id, "exclude": exclude });
    let req = Request::post("/internal/sessions/report").header(header::CONTENT_TYPE, "application/json")
        .header("x-internal-token", token).body(Body::from(body.to_string())).unwrap();
    let (code, _, body) = send(router, req).await;
    (code, body)
}

#[tokio::test]
async fn project_without_chat_gets_exactly_one() {
    let app = new_test_app();
    let st = AppState::new(app.config.clone(), app.db.clone());
    let (token, router) = (st.internal_token.clone(), build_router(st));
    let (code, first) = report(&router, &token, "HomeNas", "lead", A, "").await;
    assert_eq!((code, &first["linked"], &first["created"]), (StatusCode::OK, &true.into(), &true.into()), "{first}");
    let tid = first["thread_id"].as_str().unwrap().to_string();
    let (_, again) = report(&router, &token, "homenas", "lead", A, "").await;
    assert_eq!((&again["thread_id"], &again["created"]), (&first["thread_id"], &false.into()), "báo lại không tạo thêm");
    let (_, other) = report(&router, &token, "homenas", "dept-media", B, "").await;
    assert_eq!(other["reason"], "no_role_chat", "dự án đã có chat thì không tự thêm chat");

    let ask = Request::get("/internal/sessions/current?workspace_id=homenas&role=lead&cli=agy")
        .header("x-internal-token", &token).body(Body::empty()).unwrap();
    let (_, _, now) = send(&router, ask).await;
    assert_eq!((&now["native_id"], &now["thread_id"]), (&A.into(), &tid.clone().into()));
    let (title, role, known) = app.db.run(move |c| {
        let t = cascade_server::db::thread_repo::get_thread(c, &tid)?.unwrap();
        Ok((t.title, t.agent_role, ledger_repo::known(c)?))
    }).await.unwrap();
    assert_eq!((title.as_str(), role.as_str()), ("[HomeNas Operations] Lead", "dev-pm-lead"));
    assert!(known.contains(&("agy".into(), A.into())), "vào sổ để dọn cùng chat");
}

#[tokio::test]
async fn attaches_to_an_empty_chat_but_never_replaces_or_interrupts() {
    let app = new_test_app();
    app.db.run(|c| {
        c.execute_batch("INSERT INTO threads (id,title,workspace_id,agent_role,created_at,updated_at) VALUES ('t','L','homenas','dev-pm-lead',0,5);
            INSERT INTO messages (id,thread_id,seq,run_id,role,cli,content,status,created_at) VALUES ('m','t',1,'r','assistant','agy','','streaming',0)").unwrap();
        Ok(())
    }).await.unwrap();
    let st = AppState::new(app.config.clone(), app.db.clone());
    let (token, router) = (st.internal_token.clone(), build_router(st));
    assert_eq!(report(&router, &token, "homenas", "lead", A, "").await.1["reason"], "running");
    app.db.run(|c| { c.execute("UPDATE messages SET status = 'complete'", []).unwrap(); Ok(()) }).await.unwrap();
    assert_eq!(report(&router, &token, "homenas", "lead", A, "t").await.1["reason"], "no_role_chat", "không gắn vào chat đang gọi");
    assert_eq!(report(&router, &token, "homenas", "lead", A, "").await.1["thread_id"], "t");
    assert_eq!(report(&router, &token, "homenas", "lead", B, "").await.1["reason"], "occupied");
    let s = app.db.run(|c| list_cli_sessions(c, "t")).await.unwrap();
    assert_eq!((s.len(), s[0].native_id.as_str(), s[0].last_message_seq, s[0].turn_count), (1, A, Some(0), 0));
}

#[tokio::test]
async fn rejects_bad_requests() {
    let app = new_test_app();
    let st = AppState::new(app.config.clone(), app.db.clone());
    let (token, router) = (st.internal_token.clone(), build_router(st));
    assert_eq!(report(&router, "sai", "homenas", "lead", A, "").await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(report(&router, &token, "homenas", "lead", "../../etc", "").await.0, StatusCode::BAD_REQUEST);
    assert_eq!(report(&router, &token, "khong-co", "lead", A, "").await.1["reason"], "unknown_project");
    assert_eq!(report(&router, &token, "__root__", "lead", A, "").await.1["reason"], "unknown_project");
}
