//! Ngữ cảnh theo phiên, API phiên hiện tại cho bộ giao việc và dọn sổ lúc khởi động.

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use cascade_server::api::build_router;
use cascade_server::db::{cli_session_repo, ledger_repo};
use cascade_server::session::store;
use cascade_server::state::AppState;
use cascade_server::storage::{inventory, maintenance};
use common::{new_test_app, send};
use std::fs;

const LIVE: &str = "bbbbbbbb-0000-0000-0000-000000000001";
const GONE: &str = "bbbbbbbb-0000-0000-0000-000000000002";
const CODEX_GONE: &str = "bbbbbbbb-0000-0000-0000-000000000003";

#[tokio::test]
async fn context_size_belongs_to_one_native_session() {
    let app = new_test_app();
    let (same, moved) = app.db.run(|c| {
        c.execute("INSERT INTO threads (id,title,created_at,updated_at) VALUES ('t','T',0,0)", []).unwrap();
        store::bind(c, "t", "claude", "n1", 2, 1)?;
        store::record_context_size(c, "t", "claude", Some(332_074))?;
        store::record_context_size(c, "t", "claude", None)?;
        store::bind(c, "t", "claude", "n1", 4, 2)?;
        let same = cli_session_repo::list_cli_sessions(c, "t")?[0].ctx_tokens;
        store::bind(c, "t", "claude", "n2", 6, 3)?;
        Ok((same, cli_session_repo::list_cli_sessions(c, "t")?[0].ctx_tokens))
    }).await.unwrap();
    assert_eq!((same, moved), (Some(332_074), None));
}

#[tokio::test]
async fn startup_fills_context_and_drops_dead_ledger_rows() {
    let app = new_test_app();
    let dir = app.config.claude_home.join("projects/-x");
    fs::create_dir_all(&dir).unwrap();
    let call = |id: &str, side: bool, read: i64| format!(
        "{{\"type\":\"assistant\",\"isSidechain\":{side},\"message\":{{\"id\":\"{id}\",\"usage\":{{\"input_tokens\":1,\"cache_read_input_tokens\":{read}}}}}}}\n");
    fs::write(dir.join(format!("{LIVE}.jsonl")), [call("a", false, 10), call("b", false, 99), call("c", true, 5)].concat()).unwrap();
    app.db.run(|c| {
        c.execute("INSERT INTO threads (id,title,created_at,updated_at) VALUES ('t','T',0,0)", []).unwrap();
        cli_session_repo::attach_cli_session(c, "t", "claude", LIVE, true, 1)?;
        ledger_repo::record(c, "t", "claude")?;
        for (cli, id) in [("claude", GONE), ("codex", CODEX_GONE)] {
            c.execute("INSERT INTO native_session_ledger VALUES (?1, ?2, 't', 1)", [cli, id]).unwrap();
        }
        Ok(())
    }).await.unwrap();
    assert_eq!(maintenance::run(&app.db, &app.config).await.unwrap(), (1, 1));
    let items = inventory::collect(&app.db, &app.config).await.unwrap();
    assert_eq!((items[0].context_tokens, items[0].tokens), (Some(100), Some(3)));
    let (left, sessions) = app.db.run(|c| Ok((ledger_repo::known(c)?, cli_session_repo::list_cli_sessions(c, "t")?))).await.unwrap();
    assert_eq!(sessions[0].ctx_tokens, Some(100));
    assert!(left.contains(&("claude".into(), LIVE.into())) && !left.contains(&("claude".into(), GONE.into())));
    assert!(left.contains(&("codex".into(), CODEX_GONE.into())), "không quét được codex nào thì giữ nguyên");
}

#[tokio::test]
async fn dispatcher_asks_for_the_current_session() {
    let app = new_test_app();
    app.db.run(|c| {
        c.execute_batch("INSERT INTO threads (id,title,workspace_id,agent_role,created_at,updated_at)
            VALUES ('t','Quản lý','homenas','director',0,5)").unwrap();
        cli_session_repo::attach_cli_session(c, "t", "agy", "n-agy", true, 1)
    }).await.unwrap();
    let st = AppState::new(app.config.clone(), app.db.clone());
    let (token, router) = (st.internal_token.clone(), build_router(st));
    let ask = |token: &str, q: &str| Request::get(format!("/internal/sessions/current?{q}"))
        .header("x-internal-token", token).body(Body::empty()).unwrap();
    let (code, _, body) = send(&router, ask(&token, "workspace_id=HomeNas&role=main&cli=agy")).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!((&body["native_id"], &body["running"]), (&"n-agy".into(), &false.into()));
    let (_, _, body) = send(&router, ask(&token, "workspace_id=homenas&role=main&cli=claude")).await;
    assert!(body["found"] == true && body["native_id"].is_null());
    let (_, _, body) = send(&router, ask(&token, "workspace_id=homenas&role=main&cli=agy&exclude=t")).await;
    assert_eq!(body["found"], false);
    let (code, _, _) = send(&router, ask("sai", "workspace_id=homenas&role=main&cli=agy")).await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
}
