mod common;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use common::{new_test_app, send, setup_active_session};
use http_body_util::BodyExt;
use serde_json::json;
use tower::ServiceExt;
#[tokio::test]
async fn workspace_discovery_roles_skills_models_orchestrator_and_threads() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let (_, _, h) = send(&app.router, Request::get("/api/health").body(Body::empty()).unwrap()).await;
    assert_eq!(h["ok"], true);
    let (st, _, ws) = send(
        &app.router,
        Request::get("/api/workspaces").header(header::COOKIE, &cookie).body(Body::empty()).unwrap(),
    ).await;
    assert_eq!(st, StatusCode::OK);
    let ws_ids: Vec<&str> = ws["items"].as_array().unwrap().iter().filter_map(|v| v["id"].as_str()).collect();
    assert!(ws_ids.contains(&"__root__") && ws_ids.contains(&"homenas") && ws_ids.contains(&"omnichat"));
    let (_, _, hn_roles) = send(
        &app.router,
        Request::get("/api/workspaces/homenas/roles").header(header::COOKIE, &cookie).body(Body::empty()).unwrap(),
    ).await;
    assert_eq!(hn_roles["items"].as_array().unwrap().len(), 4);
    let (_, _, oc_roles) = send(
        &app.router,
        Request::get("/api/workspaces/omnichat/roles").header(header::COOKIE, &cookie).body(Body::empty()).unwrap(),
    ).await;
    assert_eq!(oc_roles["items"].as_array().unwrap().len(), 11);
    let (_, _, mods) = send(
        &app.router,
        Request::get("/api/models").header(header::COOKIE, &cookie).body(Body::empty()).unwrap(),
    ).await;
    assert_eq!(mods["codex"][0]["id"], "gpt-6.1-sol");
    let (_, _, mut orch) = send(
        &app.router,
        Request::get("/api/settings/orchestrator").header(header::COOKIE, &cookie).body(Body::empty()).unwrap(),
    ).await;
    orch["gemini_low_threshold_pct"] = json!(15);
    let put_req = Request::put("/api/settings/orchestrator")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::from(orch.to_string()))
        .unwrap();
    let (pst, _, pbody) = send(&app.router, put_req).await;
    assert_eq!(pst, StatusCode::OK);
    assert_eq!(pbody["gemini_low_threshold_pct"], 15);
    let bad_skills = Request::post("/api/threads")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::from(json!({
            "title": "T", "workspace_id": "omnichat",
            "skills": ["rust-pro", "security-auditor", "grill-me"]
        }).to_string()))
        .unwrap();
    assert_eq!(send(&app.router, bad_skills).await.0, StatusCode::BAD_REQUEST);
    let req_mode = Request::post("/api/threads")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::from(json!({ "title": "Req", "execution_mode": "request" }).to_string()))
        .unwrap();
    assert_eq!(send(&app.router, req_mode).await.0, StatusCode::NOT_IMPLEMENTED);
    let create = Request::post("/api/threads")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::from(json!({
            "title": "Build API", "workspace_id": "omnichat",
            "agent_role": "dev-backend", "skills": ["rust-pro", "security-auditor"]
        }).to_string()))
        .unwrap();
    let (cst, _, thr) = send(&app.router, create).await;
    assert_eq!(cst, StatusCode::CREATED);
    let tid = thr["id"].as_str().unwrap();
    let (_, _, detail) = send(&app.router, Request::get(format!("/api/threads/{tid}"))
        .header(header::COOKIE, &cookie).body(Body::empty()).unwrap()).await;
    assert_eq!(detail["has_active_run"], false);
    assert_eq!(detail["active_run_id"], serde_json::Value::Null);
    let att_sess = Request::post(format!("/api/threads/{tid}/attach-session"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::from(json!({ "cli": "agy", "native_id": "existing-conv-1" }).to_string()))
        .unwrap();
    assert_eq!(send(&app.router, att_sess).await.0, StatusCode::OK);
    let boundary = "----OmniChatTestBoundary";
    let mp_body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"thread_id\"\r\n\r\n{tid}\r\n\
         --{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"note.txt\"\r\n\
         Content-Type: text/plain\r\n\r\nhello omnichat\r\n--{boundary}--\r\n"
    );
    let up = Request::post("/api/attachments")
        .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::from(mp_body))
        .unwrap();
    let (ust, _, ubody) = send(&app.router, up).await;
    assert_eq!(ust, StatusCode::CREATED);
    let aid = ubody["id"].as_str().unwrap();
    let dl_resp = app.router.clone().oneshot(
        Request::get(format!("/api/attachments/{aid}")).header(header::COOKIE, &cookie).body(Body::empty()).unwrap()
    ).await.unwrap();
    assert_eq!(dl_resp.status(), StatusCode::OK);
    let dl_bytes = dl_resp.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&dl_bytes[..], b"hello omnichat");
    let del = Request::delete(format!("/api/threads/{tid}?cleanup_native=true"))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::empty())
        .unwrap();
    let (dst, _, dbody) = send(&app.router, del).await;
    assert_eq!(dst, StatusCode::OK);
    assert_eq!(dbody["cleanup_candidates"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn spa_and_unknown_api() {
    let dir = std::env::temp_dir().join(format!("omnichat-spa-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("index.html"), "<html>OmniChat</html>").unwrap();
    std::env::set_var("OMNICHAT_STATIC_DIR", &dir);
    let app = new_test_app();
    std::env::remove_var("OMNICHAT_STATIC_DIR");
    for path in ["/", "/threads/reloaded", "/index.html"] {
        let res = app.router.clone().oneshot(Request::get(path).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(res.headers()[header::CONTENT_TYPE], "text/html; charset=utf-8");
        assert_eq!(res.headers()[header::CACHE_CONTROL], "no-cache");
        assert_eq!(&res.into_body().collect().await.unwrap().to_bytes()[..], b"<html>OmniChat</html>");
    }
    let (status, _, body) = send(&app.router, Request::get("/api/unknown").body(Body::empty()).unwrap()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "not_found");
    std::fs::remove_dir_all(dir).unwrap();
}
