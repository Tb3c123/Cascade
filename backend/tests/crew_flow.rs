mod common;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::db::crew_repo::{self, default_member_name, PlanInput};
use cascade_server::error::AppError;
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

/// Tạo Thread `t` kèm phiên `proposed` có Marcus và Devon, trả về id phiên.
fn propose_pair(c: &rusqlite::Connection) -> Result<String, AppError> {
    c.execute("INSERT INTO threads (id, title, created_at, updated_at) VALUES ('t', 'x', 1, 1)", []).unwrap();
    let plan: PlanInput = serde_json::from_value(json!({ "title": "API", "members": [
        { "role": "backend", "cli": "claude" }, { "role": "dev-qa", "cli": "codex" }] })).unwrap();
    crew_repo::propose(c, "t", plan, cascade_server::auth::unix_now())?;
    Ok(crew_repo::get_latest(c, "t")?.unwrap().session.id)
}

#[tokio::test]
async fn handoff_never_counts_and_only_third_bugfix_escalates() {
    let app = new_test_app();
    app.db.run(|c| {
        let sid = propose_pair(c)?;
        crew_repo::set_status(c, "t", &sid, "active", 2)?;
        let post = |from: &str, to: &str, kind: &str| crew_repo::post_message(c, &sid, from, to, kind, "x", 3);
        for (from, to, kind, round) in [("Devon", "Marcus", "bugfix", 1), ("Marcus", "Devon", "handoff", 1),
            ("Devon", "Marcus", "bugfix", 2), ("Marcus", "Devon", "handoff", 1)] {
            let (msg, escalated) = post(from, to, kind)?;
            assert_eq!((msg.kind.as_str(), msg.to_name.as_str(), msg.round_no, escalated), (kind, to, round, false));
        }
        let (msg, escalated) = post("Devon", "Marcus", "bugfix")?;
        assert_eq!((msg.kind.as_str(), msg.to_name.as_str(), msg.round_no, escalated), ("escalate", "Arthur", 3, true));
        // Đã leo thang rồi thì trả bản sửa vẫn tới đúng người.
        let (msg, escalated) = post("Marcus", "Devon", "handoff")?;
        assert_eq!((msg.kind.as_str(), msg.to_name.as_str(), escalated), ("handoff", "Devon", false));
        Ok(())
    }).await.unwrap();
}

#[tokio::test]
async fn lead_done_closes_only_active_session_and_closed_session_rejects_messages() {
    let app = new_test_app();
    app.db.run(|c| {
        let sid = propose_pair(c)?;
        let status = || crew_repo::get_latest(c, "t").unwrap().unwrap().session.status;
        let done = || crew_repo::post_message(c, &sid, "Arthur", "Arthur", "done", "Xong", 3);
        done()?;
        assert_eq!(status(), "proposed", "chưa duyệt thì không được chốt");
        crew_repo::set_status(c, "t", &sid, "active", 4)?;
        done()?;
        assert_eq!(status(), "done");
        assert!(matches!(done(), Err(AppError::BadRequest(_))));
        c.execute("UPDATE crew_sessions SET status = 'cancelled'", []).unwrap();
        let late = crew_repo::post_message(c, &sid, "Devon", "Marcus", "handoff", "x", 5);
        assert!(matches!(late, Err(AppError::BadRequest(_))));
        assert_eq!(crew_repo::get_latest(c, "t")?.unwrap().messages.len(), 2);
        Ok(())
    }).await.unwrap();
}
