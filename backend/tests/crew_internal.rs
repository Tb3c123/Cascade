mod common;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::api::build_router;
use cascade_server::db::crew_repo::{latest_by_task, set_status};
use cascade_server::state::AppState;
use common::{new_test_app, send};
use serde_json::{json, Value};

async fn call(router: &Router, token: &str, what: &str, body: Value) -> (StatusCode, Value) {
    let req = Request::post(format!("/internal/crew/{what}")).header(header::CONTENT_TYPE, "application/json")
        .header("x-internal-token", token).body(Body::from(body.to_string())).unwrap();
    let (st, _, out) = send(router, req).await;
    (st, out)
}

#[tokio::test]
async fn mcp_flow_caps_packets_reports_quota_and_feeds_kanboard() {
    let app = new_test_app();
    app.db.run(|c| {
        c.execute_batch("INSERT INTO threads (id,title,kanboard_project_id,kanboard_task_id,created_at,updated_at)
            VALUES ('t','L',6,156,0,0)").unwrap();
        Ok(())
    }).await.unwrap();
    let st = AppState::new(app.config.clone(), app.db.clone());
    let (token, router) = (st.internal_token.clone(), build_router(st));
    let plan = json!({ "thread_id": "t", "title": "API", "est_rounds": 4, "members": [
        { "role": "backend", "cli": "claude" }, { "role": "dev-qa", "cli": "codex" }] });
    for what in ["propose", "send", "member", "status"] {
        assert!(call(&router, "sai", what, plan.clone()).await.0.is_client_error());
    }
    assert_eq!(call(&router, "sai", "propose", plan.clone()).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(call(&router, &token, "status", json!({ "thread_id": "t" })).await, (StatusCode::OK, Value::Null));
    let (code, snap) = call(&router, &token, "propose", plan).await;
    assert_eq!(code, StatusCode::OK, "{snap}");
    assert!(snap["session"].get("est_quota_pct").is_none());
    let clis: Vec<_> = snap["cli_quotas"].as_array().unwrap().iter().map(|q| q["cli"].as_str().unwrap()).collect();
    assert_eq!(clis, ["claude", "codex"]);

    let msg = json!({ "thread_id": "t", "from_name": "Devon", "to_name": "Marcus", "kind": "bugfix",
        "content": "ộ".repeat(2000) });
    for _ in 0..2 {
        let (_, sent) = call(&router, &token, "send", msg.clone()).await;
        assert_eq!(sent["content"].as_str().unwrap().len(), 1500, "{sent}");
    }
    let (_, third) = call(&router, &token, "send", msg).await;
    assert_eq!((&third["to_name"], &third["escalated"]), (&json!("Arthur"), &json!(true)));
    assert!(third["content"].as_str().unwrap().len() <= 1500);

    let seat = json!({ "thread_id": "t", "name": "Marcus", "state": "working" });
    assert_eq!(call(&router, &token, "member", seat).await.1["members"][0]["state"], "working");
    let map = app.db.run(|c| latest_by_task(c, 6)).await.unwrap();
    assert_eq!((&map["156"]["working_count"], &map["156"]["member_count"]), (&json!(1), &json!(2)));
    assert_eq!((&map["156"]["status"], &map["156"]["title"]), (&json!("proposed"), &json!("API")));

    let done = json!({ "thread_id": "t", "from_name": "Arthur", "to_name": "Arthur", "kind": "done", "content": "Xong" });
    let sid = snap["session"]["id"].as_str().unwrap().to_string();
    app.db.run(move |c| set_status(c, "t", &sid, "active", 1)).await.unwrap();
    assert_eq!(call(&router, &token, "send", done).await.0, StatusCode::OK);
    let done_map = app.db.run(|c| latest_by_task(c, 6)).await.unwrap();
    assert_eq!(done_map["156"]["status"], "done");

    let p2 = json!({ "thread_id": "t", "title": "API v2", "members": [{ "role": "backend", "cli": "claude" }] });
    assert_eq!(call(&router, &token, "propose", p2.clone()).await.0, StatusCode::OK);
    assert_eq!(call(&router, &token, "propose", p2).await.0, StatusCode::OK);
    let stale: i64 = app.db.run(|c| Ok(c.query_row(
        "SELECT COUNT(*) FROM crew_sessions WHERE thread_id='t' AND status='proposed'", [], |r| r.get(0)
    ).unwrap())).await.unwrap();
    assert_eq!(stale, 1);
}
