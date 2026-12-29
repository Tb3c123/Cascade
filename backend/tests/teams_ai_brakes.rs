//! 0.42.0 (C3): `decide()`, sổ cái chạy một lần, phanh cứng và Kill Switch.
#[allow(dead_code)]
mod common;

use axum::{body::Body, http::{header, Request, StatusCode}, Router};
use cascade_server::api::build_router;
use cascade_server::rooms::auto::{decide, ledger, policy, DecideCtx, Decision, Key, Policy};
use cascade_server::state::AppState;
use common::{new_test_app, send, setup_active_session};
use serde_json::{json, Value};

type Auth = Vec<(&'static str, String)>;
const NOW: i64 = 1_000_000;

async fn call(app: &Router, method: &str, url: &str, auth: &Auth, body: Value) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(url).header(header::CONTENT_TYPE, "application/json");
    for (k, v) in auth { b = b.header(*k, v); }
    let (st, _, out) = send(app, b.body(Body::from(body.to_string())).unwrap()).await;
    (st, out)
}

fn key<'a>(room_id: &'a str, msg_id: &'a str) -> Key<'a> {
    Key { host_url: "", room_id, msg_id }
}

fn ctx(policy: &Policy) -> DecideCtx<'_> {
    DecideCtx { policy, room_ai_halted: false, msg_seq: 9, msg_at: NOW, room_mark: 3, already_tried: false,
        has_running: false, count_24h: 0, chain_count: 0, soft_confirmed: false }
}

#[tokio::test]
async fn decide_checks_in_order() {
    let app = new_test_app();
    let mut p = app.db.run(policy::load).await.unwrap();
    assert_eq!((p.daily_budget, p.soft_limit, p.hard_cap, p.fail_streak), (20, 5, 12, 0));
    assert_eq!(decide(ctx(&p)), Decision::Manual, "mặc định online");
    (p.presence, p.away_plan, p.enabled_at) = ("away".into(), true, NOW);
    assert_eq!(decide(ctx(&p)), Decision::RunAwayPlan);
    for presence in ["online", "busy"] {
        let other = Policy { presence: presence.into(), ..p.clone() };
        assert_eq!(decide(ctx(&other)), Decision::Manual);
    }
    let paused = Policy { paused: true, ..p.clone() };
    assert_eq!(decide(ctx(&paused)), Decision::Skip("paused"));
    let cases = [
        (DecideCtx { room_ai_halted: true, ..ctx(&p) }, Decision::Skip("paused")),
        (DecideCtx { msg_seq: 3, ..ctx(&p) }, Decision::Skip("before_enabled")),
        (DecideCtx { msg_at: NOW - 1, ..ctx(&p) }, Decision::Skip("before_enabled")),
        (DecideCtx { already_tried: true, has_running: true, ..ctx(&p) }, Decision::Skip("already_tried")),
        (DecideCtx { has_running: true, count_24h: 20, ..ctx(&p) }, Decision::Defer("busy")),
        (DecideCtx { count_24h: 20, chain_count: 12, ..ctx(&p) }, Decision::HoldLimit("daily_budget")),
        (DecideCtx { chain_count: 4, ..ctx(&p) }, Decision::RunAwayPlan),
        (DecideCtx { chain_count: 5, ..ctx(&p) }, Decision::HoldSoftLimit),
        (DecideCtx { chain_count: 11, soft_confirmed: true, ..ctx(&p) }, Decision::RunAwayPlan),
        (DecideCtx { chain_count: 12, soft_confirmed: true, ..ctx(&p) }, Decision::HoldLimit("hard_cap")),
    ];
    for (input, want) in cases { assert_eq!(decide(input), want); }
}

#[tokio::test]
async fn ledger_runs_once_counts_and_pauses_on_two_failures() {
    let app = new_test_app();
    app.db.run(|c| {
        assert!(ledger::try_claim_once(c, key("a", "m1"), "ch", "mb", NOW)?);
        assert!(!ledger::try_claim_once(c, key("a", "m1"), "ch", "mb", NOW)?);
        assert!(ledger::has_running(c)?);
        assert!(ledger::finish(c, key("a", "m1"), "failed", "th", "", "lỗi", NOW)?);
        assert!(!ledger::finish(c, key("a", "m1"), "plan_ready", "", "", "", NOW)?);
        assert!(!ledger::try_claim_once(c, key("a", "m1"), "ch", "mb", NOW + 9)? && ledger::tried(c, key("a", "m1"))?);
        for i in 2..=20 {
            let (room, msg) = (if i % 2 == 0 { "a" } else { "b" }, format!("m{i}"));
            assert!(ledger::try_claim_once(c, key(room, &msg), "ch", "mb", NOW)?);
            ledger::finish(c, key(room, &msg), "plan_ready", "", "", "", NOW)?;
        }
        assert_eq!(ledger::count_24h(c, NOW + 60)?, 20, "gộp hai phòng");
        assert_eq!(ledger::count_24h(c, NOW + 86_400)?, 0);
        assert_eq!(ledger::count_chain(c, "", "a", "ch", "mb", NOW + 60)?, 11);
        assert_eq!(ledger::count_chain(c, "", "a", "ch", "khác", NOW + 60)?, 0);
        assert_eq!(ledger::count_chain(c, "", "a", "ch", "mb", NOW + 6 * 3600)?, 0);

        assert_eq!(policy::record_fail_streak(c, false, true, NOW)?.fail_streak, 1);
        assert_eq!(policy::record_fail_streak(c, true, true, NOW)?.fail_streak, 1, "quota không tính");
        assert_eq!(policy::record_fail_streak(c, false, false, NOW)?.fail_streak, 0);
        policy::record_fail_streak(c, false, true, NOW)?;
        let p = policy::record_fail_streak(c, false, true, NOW)?;
        assert!(p.paused && p.fail_streak == 2);
        let p = policy::save(c, Policy { paused: false, presence: "away".into(), away_plan: true, ..p }, NOW + 5)?;
        assert_eq!((p.fail_streak, p.enabled_at), (0, NOW + 5));
        Ok(())
    }).await.unwrap();
}

#[tokio::test]
async fn kill_switches_persist_and_only_host_resumes() {
    let app = new_test_app();
    let st = AppState::new(app.config.clone(), app.db.clone());
    let r = build_router(st.clone());
    let (cookie, csrf, _) = setup_active_session(&r).await;
    let host: Auth = vec![("cookie", cookie), ("x-csrf-token", csrf)];
    let (_, snap) = call(&r, "POST", "/api/rooms", &host, json!({ "name": "Wedding" })).await;
    let base = format!("/api/rooms/{}", snap["room"]["id"].as_str().unwrap());
    let who = json!({ "invite_code": snap["room"]["invite_code"], "display_name": "Minh", "device_label": "Mac" });
    let (_, joined) = call(&r, "POST", &format!("{base}/join"), &vec![], who).await;
    let peer: Auth = vec![("authorization", format!("Bearer {}", joined["peer_token"].as_str().unwrap()))];
    let msg = json!({ "body": "cũ", "target_member_id": joined["member_id"], "target_kind": "ai" });
    call(&r, "POST", &format!("{base}/messages"), &host, msg).await;

    let url = "/api/rooms/local/ai-policy";
    assert_eq!(call(&r, "GET", url, &peer, json!({})).await.0, StatusCode::UNAUTHORIZED);
    let body = json!({ "presence": "away", "away_plan": true, "daily_budget": 999, "soft_limit": 30, "hard_cap": 1 });
    let (status, out) = call(&r, "PUT", url, &host, body).await;
    let p = &out["policy"];
    assert_eq!((status, p["daily_budget"].as_i64(), p["soft_limit"].as_i64(), p["hard_cap"].as_i64()), (StatusCode::OK, Some(100), Some(20), Some(20)), "{out}");
    assert_eq!(p["enabled_since_seq"], 1);
    let (_, snap) = call(&r, "GET", &format!("{base}/snapshot"), &host, json!({})).await;
    let me = snap["members"].as_array().unwrap().iter().find(|m| m["role"] == "host").unwrap();
    assert_eq!((me["presence"].as_str(), me["ai_mode"].as_str()), (Some("away"), Some("away_plan")));

    let run = st.runs.create("run1", "th1");
    app.db.run(|c| {
        ledger::try_claim_once(c, key("a", "m1"), "ch", "mb", NOW)?;
        assert!(ledger::attach_run(c, key("a", "m1"), "th1", "run1")?);
        assert_eq!(ledger::running_threads(c, None)?, vec![("th1".into(), "run1".into())]);
        Ok(())
    }).await.unwrap();
    let (status, out) = call(&r, "POST", "/api/rooms/local/ai-stop", &host, json!({})).await;
    assert_eq!((status, out["policy"]["paused"].as_bool(), out["usage"]["running"].as_bool()), (StatusCode::OK, Some(true), Some(false)), "{out}");
    assert!(run.is_cancelled(), "lượt đang chạy phải bị hủy");
    let reopened = cascade_server::db::Db::open(&app.config.db_path).unwrap();
    assert!(reopened.run(policy::load).await.unwrap().paused, "giữ sau khởi động lại");
    assert!(!app.db.run(|c| ledger::attach_run(c, key("a", "m1"), "th1", "run2")).await.unwrap());

    let halt = format!("{base}/ai-halt");
    let (status, out) = call(&r, "POST", &halt, &peer, json!({})).await;
    assert_eq!((status, out["ai_halted_by"].as_str()), (StatusCode::OK, Some("Minh")), "{out}");
    assert_eq!(call(&r, "DELETE", &halt, &peer, json!({})).await.0, StatusCode::FORBIDDEN);
    let list = format!("{base}/messages");
    assert!(call(&r, "GET", &list, &peer, json!({})).await.1["ai_halted_at"].is_i64());
    assert_eq!(call(&r, "DELETE", &halt, &host, json!({})).await.0, StatusCode::OK);
    assert!(call(&r, "GET", &list, &peer, json!({})).await.1["ai_halted_at"].is_null());
}
