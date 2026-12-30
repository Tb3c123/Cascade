//! Phiên mồ côi do Cascade tạo: không bị ghim, và được dọn khi xoá thread sở hữu nó.

mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::db::{cli_session_repo, ledger_repo, thread_repo};
use cascade_server::orchestrator::handshake::{build_turn_prompt, HTML_HINT};
use cascade_server::session::header::UI_GATE_HINT;
use cascade_server::storage::inventory;
use common::{new_test_app, send, setup_active_session};
use std::fs::{self, File};
use std::path::Path;
use std::time::{Duration, SystemTime};

const ORPHAN: &str = "aaaaaaaa-0000-0000-0000-000000000001";
const LINKED: &str = "aaaaaaaa-0000-0000-0000-000000000002";
const MOVED: &str = "aaaaaaaa-0000-0000-0000-000000000003";
const EXTERNAL: &str = "aaaaaaaa-0000-0000-0000-000000000004";

fn put_session(dir: &Path, id: &str) {
    let path = dir.join(format!("{id}.jsonl"));
    fs::create_dir_all(dir).unwrap();
    fs::write(&path, "{\"customTitle\":\"[cascade] [Cascade] Lead\"}\n").unwrap();
    let old = SystemTime::now() - Duration::from_secs(3600);
    File::options().write(true).open(&path).unwrap().set_modified(old).unwrap();
}

#[tokio::test]
async fn orphans_are_unpinned_and_removed_with_their_thread() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let dir = app.config.claude_home.join("projects/-x-cascade");
    for id in [ORPHAN, LINKED, MOVED, EXTERNAL] {
        put_session(&dir, id);
    }
    app.db.run(|c| {
        c.execute_batch("INSERT INTO threads (id,title,created_at,updated_at) VALUES ('ta','A',0,0),('tb','B',0,0)").unwrap();
        // Như Tiếp nối/Revert: phiên đầu bị thay bằng phiên mới, chỉ sổ còn nhớ.
        cli_session_repo::attach_cli_session(c, "ta", "claude", ORPHAN, true, 1)?;
        ledger_repo::record(c, "ta", "claude")?;
        cli_session_repo::attach_cli_session(c, "ta", "claude", LINKED, true, 2)?;
        ledger_repo::record(c, "ta", "claude")?;
        // Sổ ghi cho A nhưng giờ B đang dùng: không được xoá theo A.
        c.execute("INSERT INTO native_session_ledger VALUES ('claude', ?1, 'ta', 3)", [MOVED]).unwrap();
        cli_session_repo::attach_cli_session(c, "tb", "claude", MOVED, false, 3)
    }).await.unwrap();

    let items = inventory::collect(&app.db, &app.config).await.unwrap();
    let get = |id: &str| items.iter().find(|c| c.native_id == id).unwrap();
    assert_eq!((get(ORPHAN).from_cascade, get(ORPHAN).thread_id.as_deref()), (true, None));
    assert_eq!(get(ORPHAN).lock, None, "mồ côi do Cascade tạo phải tích chọn được");
    assert_eq!(get(EXTERNAL).lock, Some("pinned"), "phiên Lead ngoài Cascade vẫn ghim");
    assert_eq!((get(LINKED).lock, get(MOVED).lock), (Some("pinned"), Some("pinned")));

    let owned = app.db.run(|c| ledger_repo::owned_sessions(c, "ta")).await.unwrap();
    let mut ids: Vec<&str> = owned.iter().map(|s| s.native_id.as_str()).collect();
    ids.sort();
    assert_eq!(ids, [ORPHAN, LINKED]);

    let req = Request::delete("/api/threads/ta")
        .header(header::COOKIE, &cookie).header("x-csrf-token", &csrf).body(Body::empty()).unwrap();
    let (st, _, body) = send(&app.router, req).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(body["cleanup"]["deleted"].as_array().unwrap().len(), 2, "{body}");
    assert!(body["cleanup"]["failed"].as_array().unwrap().is_empty(), "{body}");
    for (id, kept) in [(ORPHAN, false), (LINKED, false), (MOVED, true), (EXTERNAL, true)] {
        assert_eq!(dir.join(format!("{id}.jsonl")).exists(), kept, "{id}");
    }
    let known = app.db.run(ledger_repo::known).await.unwrap();
    assert!(!known.iter().any(|(_, id)| id == ORPHAN || id == LINKED));
    assert!(known.iter().any(|(_, id)| id == MOVED), "phiên của B vẫn trong sổ");
}

#[tokio::test]
async fn project_threads_are_told_to_write_plans_as_html() {
    let app = new_test_app();
    let ws = app.config.workspace_root.join("Cascade").to_string_lossy().into_owned();
    let (proj, free) = app.db.run(move |c| {
        c.execute("INSERT INTO threads (id,title,workspace_id,workspace_path,created_at,updated_at) VALUES ('tp','P','cascade',?1,0,0)", [ws]).unwrap();
        c.execute("INSERT INTO threads (id,title,created_at,updated_at) VALUES ('tf','F',0,0)", []).unwrap();
        Ok((thread_repo::get_thread(c, "tp")?.unwrap(), thread_repo::get_thread(c, "tf")?.unwrap()))
    }).await.unwrap();
    let (with_ws, _) = build_turn_prompt(&proj, &app.config, "claude", &[], &[], "Lập kế hoạch");
    let (sandbox, _) = build_turn_prompt(&free, &app.config, "claude", &[], &[], "Chào");
    assert!(with_ws.contains("[Cascade Context]") && with_ws.contains(HTML_HINT.trim()));
    assert!(with_ws.contains("factory_propose") && with_ws.contains(UI_GATE_HINT.trim()));
    assert!(with_ws.contains(".ai/") && with_ws.ends_with("[Yêu cầu hiện tại]\nLập kế hoạch"));
    assert!(sandbox.contains("[Cascade Context]") && !sandbox.contains(HTML_HINT.trim()) && !sandbox.contains(UI_GATE_HINT.trim()));
}
