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
    let (st, _, ws) = send(&app.router,
        Request::get("/api/workspaces").header(header::COOKIE, &cookie).body(Body::empty()).unwrap(),
    ).await;
    assert_eq!(st, StatusCode::OK);
    let ws_ids: Vec<&str> = ws["items"].as_array().unwrap().iter().filter_map(|v| v["id"].as_str()).collect();
    assert!(!ws_ids.contains(&"__root__"), "đã gỡ Toàn Workspace: {ws_ids:?}");
    assert!(ws_ids.contains(&"homenas") && ws_ids.contains(&"cascade"));
    let (_, _, hn_roles) = send(&app.router,
        Request::get("/api/workspaces/homenas/roles").header(header::COOKIE, &cookie).body(Body::empty()).unwrap(),
    ).await;
    assert_eq!(hn_roles["items"].as_array().unwrap().len(), 4);
    let (_, _, oc_roles) = send(&app.router,
        Request::get("/api/workspaces/cascade/roles").header(header::COOKIE, &cookie).body(Body::empty()).unwrap(),
    ).await;
    assert_eq!(oc_roles["items"].as_array().unwrap().len(), 11);
    let (_, _, mods) = send(&app.router,
        Request::get("/api/models").header(header::COOKIE, &cookie).body(Body::empty()).unwrap(),
    ).await;
    assert_eq!(mods["codex"][0]["id"], "gpt-6.1-sol");
    assert_eq!(mods["agy"][0]["id"], "gemini-4-hydrogen");
    assert_eq!(mods["agy"][0]["efforts"], json!(["low", "medium"]));
    let (_, _, mut orch) = send(
        &app.router,
        Request::get("/api/settings/orchestrator").header(header::COOKIE, &cookie).body(Body::empty()).unwrap(),
    ).await;
    assert_eq!(orch["tier_map"]["balanced"]["agy"]["model"], "gemini-4-hydrogen");
    orch.as_object_mut().unwrap().remove("auto_wrap_up");
    orch["gemini_low_threshold_pct"] = json!(15);
    let put_req = Request::put("/api/settings/orchestrator")
        .header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &cookie).header("x-csrf-token", &csrf)
        .body(Body::from(orch.to_string())).unwrap();
    let (pst, _, pbody) = send(&app.router, put_req).await;
    assert_eq!(pst, StatusCode::OK);
    assert_eq!(pbody["gemini_low_threshold_pct"], 15);
    assert_eq!(pbody["auto_wrap_up"], false);
    let bad_skills = Request::post("/api/threads")
        .header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &cookie).header("x-csrf-token", &csrf)
        .body(Body::from(json!({
            "title": "T", "workspace_id": "cascade",
            "skills": ["rust-pro", "security-auditor", "grill-me"]
        }).to_string())).unwrap();
    assert_eq!(send(&app.router, bad_skills).await.0, StatusCode::BAD_REQUEST);
    let req_mode = Request::post("/api/threads")
        .header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &cookie).header("x-csrf-token", &csrf)
        .body(Body::from(json!({ "title": "Req", "execution_mode": "request" }).to_string())).unwrap();
    assert_eq!(send(&app.router, req_mode).await.0, StatusCode::NOT_IMPLEMENTED);
    let create = Request::post("/api/threads")
        .header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &cookie).header("x-csrf-token", &csrf)
        .body(Body::from(json!({
            "title": "Build API", "workspace_id": "cascade",
            "agent_role": "dev-backend", "skills": ["rust-pro", "security-auditor"]
        }).to_string())).unwrap();
    let (cst, _, thr) = send(&app.router, create).await;
    assert_eq!(cst, StatusCode::CREATED);
    let tid = thr["id"].as_str().unwrap();
    let (_, _, detail) = send(&app.router, Request::get(format!("/api/threads/{tid}"))
        .header(header::COOKIE, &cookie).body(Body::empty()).unwrap()).await;
    assert_eq!(detail["has_active_run"], false);
    assert_eq!(detail["active_run_id"], serde_json::Value::Null);
    let att_sess = Request::post(format!("/api/threads/{tid}/attach-session"))
        .header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &cookie).header("x-csrf-token", &csrf)
        .body(Body::from(json!({ "cli": "agy", "native_id": "existing-conv-1" }).to_string()))
        .unwrap();
    assert_eq!(send(&app.router, att_sess).await.0, StatusCode::OK);
    let boundary = "----CascadeTestBoundary";
    let mp_body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"thread_id\"\r\n\r\n{tid}\r\n\
         --{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"note.txt\"\r\n\
         Content-Type: text/plain\r\n\r\nhello cascade\r\n--{boundary}--\r\n"
    );
    let up = Request::post("/api/attachments")
        .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
        .header(header::COOKIE, &cookie).header("x-csrf-token", &csrf)
        .body(Body::from(mp_body)).unwrap();
    let (ust, _, ubody) = send(&app.router, up).await;
    assert_eq!(ust, StatusCode::CREATED);
    let aid = ubody["id"].as_str().unwrap();
    let dl_resp = app.router.clone().oneshot(
        Request::get(format!("/api/attachments/{aid}")).header(header::COOKIE, &cookie).body(Body::empty()).unwrap()
    ).await.unwrap();
    assert_eq!(dl_resp.status(), StatusCode::OK);
    let dl_bytes = dl_resp.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&dl_bytes[..], b"hello cascade");
    let del = Request::delete(format!("/api/threads/{tid}?cleanup_native=true"))
        .header(header::COOKIE, &cookie).header("x-csrf-token", &csrf)
        .body(Body::empty()).unwrap();
    let (dst, _, dbody) = send(&app.router, del).await;
    assert_eq!(dst, StatusCode::OK);
    assert_eq!(dbody["deleted"], true);
    assert!(dbody["cleanup"].is_object());
}
#[tokio::test]
async fn spa_and_unknown_api() {
    let dir = std::env::temp_dir().join(format!("cascade-spa-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("index.html"), "<html>Cascade</html>").unwrap();
    std::env::set_var("CASCADE_STATIC_DIR", &dir);
    let app = new_test_app();
    std::env::remove_var("CASCADE_STATIC_DIR");
    for path in ["/", "/threads/reloaded", "/index.html"] {
        let res = app.router.clone().oneshot(Request::get(path).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(res.headers()[header::CONTENT_TYPE], "text/html; charset=utf-8");
        assert_eq!(res.headers()[header::CACHE_CONTROL], "no-cache");
        assert_eq!(&res.into_body().collect().await.unwrap().to_bytes()[..], b"<html>Cascade</html>");
    }
    let (status, _, body) = send(&app.router, Request::get("/api/unknown").body(Body::empty()).unwrap()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "not_found");
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn agy_grouping_and_existing_schema_migration() {
    use cascade_server::{db::schema::init_schema, workspace::models::{group_agy_models, parse_agy_models, ModelItem}};
    let raw = "opus-xhigh\tOpus (XHIGH)\nplain\tPlain\nopus-low\tOpus (Low)\nopus-high\tOpus (HIGH)\nopus-medium\tOpus (medium)\nopus-low\tOpus (Low)\n";
    let grouped = group_agy_models(raw.lines().map(|l| {
        let (id, label) = l.split_once('\t').unwrap();
        ModelItem { id: id.into(), label: label.into(), pool: "3p".into(), heavy: true, efforts: vec![] }
    }).collect());
    assert_eq!((&*grouped[0].id, &*grouped[0].label, &*grouped[0].pool), ("opus", "Opus", "3p"));
    assert!(!grouped[0].heavy);
    assert_eq!(grouped[1].id, "plain");
    assert!(grouped[1].efforts.is_empty());
    assert_eq!(parse_agy_models(raw)[0].efforts, grouped[0].efforts);
    assert_eq!(grouped[0].efforts, ["low", "medium", "high", "xhigh"]);
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE threads(id TEXT PRIMARY KEY, updated_at INTEGER); INSERT INTO threads VALUES ('old', 1);").unwrap();
    init_schema(&conn).unwrap();
    init_schema(&conn).unwrap();
    let row: (String, Option<String>, Option<String>) = conn.query_row(
        "SELECT id, parent_thread_id, checkpoint_summary FROM threads", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    ).unwrap();
    assert_eq!(row, ("old".into(), None, None));
}
