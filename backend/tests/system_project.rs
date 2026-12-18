//! Mã Cascade ở <Workspace>/cascade/app: là dự án hệ thống, không trùng với liên kết cũ, không xoá được.

mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::workspace::{discovery, resolve_workspace_cwd};
use common::{new_test_app, send, setup_active_session};
use std::fs;

#[tokio::test]
async fn moved_app_is_one_system_project() {
    let app = new_test_app();
    let ws = app.config.workspace_root.clone();
    // Trước khi dời: Cascade là dự án thường, chưa có mục hệ thống.
    let before = discovery::discover_projects(&ws).unwrap();
    assert_eq!(before.iter().find(|p| p.id == "cascade").unwrap().kind, "standalone_dev");

    // Dời như move_app.py: thư mục thật sang cascade/app, để liên kết tên cũ, kit nằm cạnh.
    fs::create_dir_all(ws.join("cascade")).unwrap();
    fs::rename(ws.join("Cascade"), ws.join("cascade/app")).unwrap();
    std::os::unix::fs::symlink("cascade/app", ws.join("Cascade")).unwrap();
    std::os::unix::fs::symlink("../shared", ws.join("cascade/kit")).unwrap();

    let after = discovery::discover_projects(&ws).unwrap();
    let cascade: Vec<_> = after.iter().filter(|p| p.id == "cascade").collect();
    assert_eq!(cascade.len(), 1, "liên kết cũ không thành dự án thứ hai: {after:?}");
    assert_eq!((cascade[0].kind.as_str(), cascade[0].dir.clone()), ("system", ws.join("cascade/app")));
    assert!(after.iter().any(|p| p.id == "homenas"), "dự án khác vẫn còn");
    assert!(!after.iter().any(|p| p.dir.ends_with("cascade")), "thư mục hệ thống không phải dự án");

    let (id, cwd) = resolve_workspace_cwd(&app.config, Some("cascade"), "t").unwrap();
    assert_eq!((id.as_deref(), cwd), (Some("cascade"), fs::canonicalize(ws.join("cascade/app")).unwrap()));

    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let req = Request::delete("/api/workspaces/cascade?delete_files=true")
        .header(header::COOKIE, &cookie).header("x-csrf-token", &csrf).body(Body::empty()).unwrap();
    let (st, _, body) = send(&app.router, req).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
    assert!(ws.join("cascade/app/project.yaml").is_file(), "mã Cascade vẫn còn");
}
