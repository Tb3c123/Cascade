mod common;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::db::crew_repo::default_member_name;
use common::{new_test_app, send, setup_active_session};
use serde_json::{json, Value};

#[test]
fn member_names_are_fixed_per_role() {
    let table = [("lead", "dev-pm-lead", "Arthur"), ("architect", "dev-architect", "Sofia"),
        ("backend", "dev-backend", "Marcus"), ("frontend", "dev-frontend", "Elena"),
        ("qa", "dev-qa", "Devon"), ("review", "dev-review", "Lucas"), ("docs", "dev-docs", "Noah"),
        ("reporter", "dev-reporter", "Claire")];
    for (short, full, name) in table {
        assert_eq!(default_member_name(short), name);
        assert_eq!(default_member_name(full), name);
    }
    assert_eq!(default_member_name("la-lung"), "Alex");
}

#[tokio::test]
async fn propose_approve_then_third_bugfix_escalates_to_lead() {
    let app = new_test_app();
    let router = app.router.clone();
    let (cookie, csrf, _) = setup_active_session(&router).await;
    let post = |url: String, body: Value| Request::post(url).header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie).header("x-csrf-token", &csrf).body(Body::from(body.to_string())).unwrap();
    let get = |url: String| Request::get(url).header(header::COOKIE, &cookie).body(Body::empty()).unwrap();
    let (_, _, thr) = send(&router, post("/api/threads".into(), json!({ "title": "Crew" }))).await;
    let base = format!("/api/threads/{}/crew", thr["id"].as_str().unwrap());

    let anon = Request::get(base.as_str()).body(Body::empty()).unwrap();
    assert_eq!(send(&router, anon).await.0, StatusCode::UNAUTHORIZED);
    let (st, _, empty) = send(&router, get(base.clone())).await;
    assert_eq!((st, empty), (StatusCode::OK, Value::Null));

    let plan = json!({ "title": "API", "members": [
        { "role": "backend", "cli": "claude" }, { "role": "dev-qa", "cli": "codex" }] });
    let (st, _, snap) = send(&router, post(format!("{base}/propose"), plan)).await;
    assert_eq!(st, StatusCode::OK, "{snap}");
    assert_eq!(snap["session"]["status"], "proposed");
    assert_eq!(snap["members"][0]["name"], "Marcus");
    assert_eq!(snap["members"][1]["name"], "Devon");
    let approve = json!({ "session_id": snap["session"]["id"], "action": "approve" });
    let (_, _, active) = send(&router, post(format!("{base}/approve"), approve.clone())).await;
    assert_eq!(active["session"]["status"], "active");
    assert_eq!(send(&router, post(format!("{base}/approve"), approve)).await.0, StatusCode::CONFLICT);

    let bug = |from: &str, to: &str| post(format!("{base}/messages"),
        json!({ "from_name": from, "to_name": to, "kind": "bugfix", "content": "case 400" }));
    for (round, from, to) in [(1, "Devon", "Marcus"), (2, "@devon", "marcus")] {
        let (st, _, msg) = send(&router, bug(from, to)).await;
        assert_eq!(st, StatusCode::OK, "{msg}");
        assert_eq!((&msg["kind"], &msg["to_name"], &msg["escalated"]), (&json!("bugfix"), &json!("Marcus"), &json!(false)));
        assert_eq!(msg["round_no"], round);
    }
    // Đảo chiều vẫn là cùng một cặp.
    let (_, _, third) = send(&router, bug("Marcus", "Devon")).await;
    assert_eq!((&third["kind"], &third["to_name"], &third["escalated"]), (&json!("escalate"), &json!("Arthur"), &json!(true)));
    assert_eq!(third["round_no"], 3);
    assert_eq!(third["content"], "[Leo thang 2 vòng] case 400");
    assert_eq!(send(&router, bug("Devon", "Ai-do")).await.0, StatusCode::BAD_REQUEST);

    let patch = json!({ "state": "working", "thinking_summary": "đang sửa" });
    let (_, _, after) = send(&router, post(format!("{base}/members/Marcus"), patch)).await;
    assert_eq!(after["members"][0]["state"], "working");
    assert_eq!(after["members"][0]["cli"], "claude");
    assert_eq!(after["messages"].as_array().unwrap().len(), 3);
}
