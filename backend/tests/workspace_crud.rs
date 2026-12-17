mod common;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::db::cli_session_repo;
use cascade_server::runner::agy_project;
use common::{new_test_app, send, setup_active_session};
use serde_json::json;
use std::fs;

#[tokio::test]
async fn create_and_delete_workspace_and_thread_1_to_1() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;

    // 1. Create workspace -> creates folder + agy project JSON
    let req = Request::post("/api/workspaces")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::from(json!({ "name": "AlphaApp" }).to_string()))
        .unwrap();
    let (st, _, ws) = send(&app.router, req).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ws["id"], "alphaapp");
    let proj_dir = app.config.workspace_root.join("AlphaApp");
    assert!(proj_dir.join("project.yaml").is_file());
    assert!(proj_dir.join("AGENTS.md").is_file());
    let agy_dir = agy_project::projects_dir(&app.config);
    assert_eq!(fs::read_dir(&agy_dir).unwrap().count(), 1);

    // 2. Create thread in AlphaApp + attach app-owned claude session file
    let req = Request::post("/api/threads")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::from(json!({ "title": "Init", "workspace_id": "alphaapp" }).to_string()))
        .unwrap();
    let (st, _, thr) = send(&app.router, req).await;
    assert_eq!(st, StatusCode::CREATED);
    let tid = thr["id"].as_str().unwrap().to_string();

    let real_proj = fs::canonicalize(&proj_dir).unwrap();
    let enc = real_proj.to_string_lossy().replace('/', "-");
    let claude_proj = app.config.claude_home.join("projects").join(enc);
    fs::create_dir_all(&claude_proj).unwrap();
    let sess_file = claude_proj.join("11111111-2222-4333-8444-555555555555.jsonl");
    fs::write(&sess_file, "{\"type\":\"user\"}\n").unwrap();
    let tid_c = tid.clone();
    app.db.run(move |conn| {
        cli_session_repo::attach_cli_session(conn, &tid_c, "claude", "11111111-2222-4333-8444-555555555555", true, 100)
    }).await.unwrap();

    // 3. Delete thread -> automatically deletes app-owned claude .jsonl
    let req = Request::delete(format!("/api/threads/{tid}"))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::empty())
        .unwrap();
    let (st, _, del_res) = send(&app.router, req).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(del_res["deleted"], true);
    assert!(!sess_file.exists(), "phiên claude do Cascade tạo phải bị xoá 1:1");

    // 4. Delete workspace (keep files) -> removes agy project JSON, keeps proj_dir
    let req = Request::delete("/api/workspaces/alphaapp")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::empty())
        .unwrap();
    let (st, _, del_ws) = send(&app.router, req).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(del_ws["agy_project_removed"], true);
    assert_eq!(del_ws["files_deleted"], false);
    assert_eq!(fs::read_dir(&agy_dir).unwrap().count(), 0);
    assert!(proj_dir.is_dir(), "mặc định phải giữ nguyên mã nguồn trên đĩa");
}
