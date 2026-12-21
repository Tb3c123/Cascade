mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use common::{new_test_app, send, setup_active_session};
use serde_json::json;
use std::fs;

#[tokio::test]
async fn link_and_unlink_external_folder_preserves_files() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let ext_dir = app.root.join("external_repo");
    fs::create_dir_all(&ext_dir).unwrap();
    fs::write(ext_dir.join("README.md"), "# External").unwrap();

    let req = Request::builder()
        .method("POST")
        .uri("/api/workspaces")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({
            "mode": "link",
            "name": "My External Repo",
            "path": ext_dir.to_string_lossy()
        }).to_string()))
        .unwrap();
    let (status, _, created) = send(&app.router, req).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(created["kind"], "linked");
    let ws_id = created["id"].as_str().unwrap().to_string();

    let thr_req = Request::builder()
        .method("POST")
        .uri("/api/threads")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({
            "title": "Test linked",
            "workspace_id": ws_id
        }).to_string()))
        .unwrap();
    let (thr_status, _, _) = send(&app.router, thr_req).await;
    assert_eq!(thr_status, StatusCode::CREATED);

    let del_req = Request::builder()
        .method("DELETE")
        .uri(format!("/api/workspaces/{ws_id}?delete_files=true"))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::empty())
        .unwrap();
    let (del_status, _, del_body) = send(&app.router, del_req).await;
    assert_eq!(del_status, StatusCode::OK);
    assert_eq!(del_body["files_deleted"], false);
    assert!(ext_dir.join("README.md").is_file());
}

#[tokio::test]
async fn local_desktop_auto_login_issues_active_session() {
    let app = new_test_app();
    std::env::set_var("CASCADE_LOCAL_DESKTOP", "1");
    let req = Request::builder().uri("/api/auth/me").body(Body::empty()).unwrap();
    let (status, hdrs, body) = send(&app.router, req).await;
    std::env::remove_var("CASCADE_LOCAL_DESKTOP");
    assert_eq!(status, StatusCode::OK);
    assert!(hdrs.get(header::SET_COOKIE).is_some());
    assert_eq!(body["setup_required"], false);
    assert_eq!(body["stage"], "active");
    assert!(body["csrf_token"].as_str().is_some_and(|s| !s.is_empty()));
}

#[tokio::test]
async fn browse_dirs_and_patch_workspace_folder() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let sub = app.root.join("picker_root");
    let target = sub.join("my_app");
    fs::create_dir_all(&target).unwrap();

    let list_req = Request::builder()
        .uri(format!("/api/fs/dirs?path={}", sub.to_string_lossy()))
        .header(header::COOKIE, &cookie)
        .body(Body::empty()).unwrap();
    let (st, _, listed) = send(&app.router, list_req).await;
    assert_eq!(st, StatusCode::OK);
    assert!(listed["dirs"].as_array().unwrap().iter().any(|d| d["name"] == "my_app"));

    let mk_req = Request::builder()
        .method("POST").uri("/api/fs/dirs")
        .header(header::COOKIE, &cookie).header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "parent": sub.to_string_lossy(), "name": "new_sub" }).to_string())).unwrap();
    let (mst, _, mk) = send(&app.router, mk_req).await;
    assert_eq!(mst, StatusCode::OK);
    assert!(mk["path"].as_str().unwrap().ends_with("new_sub"));

    let thr_req = Request::builder()
        .method("POST").uri("/api/threads")
        .header(header::COOKIE, &cookie).header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "title": "Old cwd", "workspace_id": "homenas" }).to_string())).unwrap();
    let (tst, _, thr) = send(&app.router, thr_req).await;
    assert_eq!(tst, StatusCode::CREATED);
    let tid = thr["id"].as_str().unwrap().to_string();

    let patch_req = Request::builder()
        .method("PATCH")
        .uri("/api/workspaces/homenas")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "path": target.to_string_lossy(), "name": "HomeNas Linked" }).to_string()))
        .unwrap();
    let (pst, _, updated) = send(&app.router, patch_req).await;
    assert_eq!(pst, StatusCode::OK);
    assert_eq!(updated["id"], "homenas");
    assert_eq!(updated["name"], "HomeNas Linked");
    assert_eq!(updated["kind"], "linked");

    let get_thr = Request::builder().uri(format!("/api/threads/{tid}")).header(header::COOKIE, &cookie).body(Body::empty()).unwrap();
    let (gst, _, thr_after) = send(&app.router, get_thr).await;
    assert_eq!(gst, StatusCode::OK);
    assert_eq!(thr_after["thread"]["workspace_path"].as_str().unwrap(), target.canonicalize().unwrap().to_string_lossy());
}
