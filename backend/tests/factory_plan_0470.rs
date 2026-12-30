//! 0.47.0: Goal cố định, khóa tuần tự từng mốc và đội hình vai.
mod common;
mod delegate_rig;
mod factory_rig_0470;
use axum::http::StatusCode;
use factory_rig_0470::{milestone, po};
use serde_json::{json, Value};

#[tokio::test]
async fn propose_requires_goal_and_ordered_milestones() {
    let p = po().await;
    let two = json!([milestone("M1", "dev"), milestone("M2", "qc")]);
    let bad = [
        ("", two.clone()),
        ("ngắn", two.clone()),
        ("Khóa mục tiêu phát hành", json!([milestone("M1", "dev")])),
        ("Khóa mục tiêu phát hành", json!([milestone("M1", "dev"), milestone("m1", "qc")])),
        ("Khóa mục tiêu phát hành", json!([milestone("M1", "dev"), milestone("M2", "ship")])),
        ("Khóa mục tiêu phát hành", json!([milestone("M1", "deliver"), milestone("M2", "dev")])),
        ("Khóa mục tiêu phát hành", json!([milestone("M1", "dev"), { "id": "M2", "title": " ", "stage": "qc", "acceptance": "x" }])),
    ];
    for (goal, list) in bad {
        let (code, out) = p.propose(goal, list.clone()).await;
        assert_eq!(code, StatusCode::BAD_REQUEST, "{goal} {list} {out}");
    }
    assert_eq!(p.internal("status", json!({})).await.1, Value::Null, "đề xuất sai không để lại phiên");
    let (_, snap) = p.propose("Khóa mục tiêu phát hành", two).await;
    assert_eq!((&snap["plan"]["milestones"][0]["status"], &snap["plan"]["locked_at"], &snap["deliver_approved_at"]),
        (&json!("pending"), &Value::Null, &Value::Null), "{snap}");
    assert!(snap["crew_roles"].as_array().unwrap().iter().any(|r| r["id"] == "dev-qa-tester"), "{snap}");
}

#[tokio::test]
async fn milestones_advance_strictly_in_order() {
    let p = po().await;
    let (_, snap) = p.propose("Khóa mục tiêu phát hành", json!([milestone("M1", "dev"), milestone("M2", "dev")])).await;
    assert_eq!(p.done("M1").await.0, StatusCode::CONFLICT, "chưa duyệt");
    let (_, ok) = p.act(&snap["session_id"], "approve").await;
    assert_eq!(ok["plan"]["milestones"][0]["status"], "in_progress");
    assert!(ok["plan"]["locked_at"].is_i64(), "{ok}");
    let (code, out) = p.done("M2").await;
    assert_eq!(code, StatusCode::CONFLICT);
    assert!(out.to_string().contains("M1"), "{out}");
    let empty = json!({ "milestone_id": "M1", "status": "done", "summary": " " });
    assert_eq!(p.internal("milestone", empty).await.0, StatusCode::BAD_REQUEST);
    let (_, next) = p.done("M1").await;
    let m = &next["plan"]["milestones"];
    assert_eq!((&m[0]["status"], &m[1]["status"], &m[0]["summary"]), (&json!("done"), &json!("in_progress"), &json!("đạt")));
    assert!(m[0]["completed_at"].is_i64() && next["rev"].as_i64() > ok["rev"].as_i64(), "{next}");
    assert_eq!(p.done("M1").await.0, StatusCode::CONFLICT);
}

#[tokio::test]
async fn disabled_or_unknown_roles_never_fall_back_to_write() {
    let p = po().await;
    p.approved(json!([milestone("M1", "dev"), milestone("M2", "qc")])).await;
    std::fs::write(p.r.app.config.data_dir.join("roles.json"),
        json!({ "version": 1, "global": { "dev-backend": { "name": "BE", "aliases": ["be"], "enabled": false } } }).to_string()).unwrap();
    for (role, code) in [("be", StatusCode::CONFLICT), ("dev-backend", StatusCode::CONFLICT), ("ai-do", StatusCode::BAD_REQUEST)] {
        let (got, out) = p.sync(role).await;
        assert_eq!(got, code, "{role} {out}");
        assert!(out.to_string().contains("đang tắt trong Cài đặt"), "{out}");
    }
    assert_eq!(p.r.spawned(), 0);
}
