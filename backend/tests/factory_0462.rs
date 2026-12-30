//! 0.46.2: cổng duyệt (R1), vòng Dev ↔ QC tối đa 3, khởi động lại, R3 và bằng chứng.
mod common;
use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use cascade_server::{api::build_router, factory::{interrupt_thread, repo}, state::AppState};
use common::{new_test_app, send, setup_active_session, TestApp};
use serde_json::{json, Value};

/// Hai mốc dev để các vòng Dev ↔ QC chạy sau khi đánh dấu xong cả hai.
fn proposal(extra: Value) -> Value {
    let mut body = json!({ "title": "API", "goal": "API chạy đúng hợp đồng", "milestones": [
        { "id": "M1", "title": "BE", "stage": "dev", "acceptance": "test xanh" },
        { "id": "M2", "title": "FE", "stage": "dev", "acceptance": "build xanh" }] });
    body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    body
}

struct Rig { app: TestApp, st: AppState, router: Router, cookie: String, csrf: String }

async fn rig() -> Rig {
    let app = new_test_app();
    app.db.run(|c| Ok(c.execute_batch("INSERT INTO threads (id,title,created_at,updated_at) VALUES ('t','L',0,0)").unwrap()))
        .await.unwrap();
    let st = AppState::new(app.config.clone(), app.db.clone());
    let router = build_router(st.clone());
    let (cookie, csrf, _) = setup_active_session(&router).await;
    Rig { app, st, router, cookie, csrf }
}

impl Rig {
    async fn call(&self, method: Method, uri: &str, body: Value) -> (StatusCode, Value) {
        let req = Request::builder().method(method).uri(uri).header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &self.cookie).header("x-csrf-token", &self.csrf)
            .header("x-internal-token", &self.st.internal_token).body(Body::from(body.to_string())).unwrap();
        let (code, _, out) = send(&self.router, req).await;
        (code, out)
    }
    async fn internal(&self, what: &str, mut body: Value) -> (StatusCode, Value) {
        body["thread_id"] = json!("t");
        self.call(Method::POST, &format!("/internal/factory/{what}"), body).await
    }
    async fn act(&self, sid: &Value, action: &str) -> (StatusCode, Value) {
        self.call(Method::POST, "/api/threads/t/factory/action", json!({ "session_id": sid, "action": action })).await
    }
    /// Tạo một bước đang chạy, trả `step_id`.
    async fn start(&self, stage: &str, round: i64) -> (StatusCode, Value) {
        let body = json!({ "stage": stage, "role": format!("dev-{stage}"), "round_no": round, "status": "running" });
        let (code, snap) = self.internal("step", body).await;
        (code, snap["steps"].as_array().and_then(|s| s.last()).map_or(Value::Null, |s| s["id"].clone()))
    }
    async fn finish(&self, id: &Value, defects: i64, summary: &str) -> Value {
        let body = json!({ "step_id": id, "status": "done", "defects": defects, "summary": summary, "evidence": { "exit": 1 } });
        let (code, snap) = self.internal("step", body).await;
        assert_eq!(code, StatusCode::OK, "{snap}");
        snap
    }
    async fn round(&self, round: i64, defects: i64, summary: &str) -> Value {
        let (_, dev) = self.start("dev", round).await;
        self.finish(&dev, 0, "xong").await;
        let (_, qc) = self.start("qc", round).await;
        self.finish(&qc, defects, summary).await
    }
    async fn milestones(&self) {
        for id in ["M1", "M2"] {
            let body = json!({ "milestone_id": id, "status": "done", "summary": "đạt" });
            assert_eq!(self.internal("milestone", body).await.0, StatusCode::OK);
        }
    }
    async fn approved(&self) -> Value {
        let (_, snap) = self.internal("propose", proposal(json!({}))).await;
        let sid = snap["session_id"].clone();
        assert_eq!(self.act(&sid, "approve").await.0, StatusCode::OK);
        self.milestones().await;
        sid
    }
}

#[tokio::test]
async fn approval_gate_qc_rounds_extend_and_accept() {
    let r = rig().await;
    assert_eq!(r.call(Method::GET, "/api/threads/t/factory", Value::Null).await, (StatusCode::OK, Value::Null));
    let (_, snap) = r.internal("propose", proposal(json!({ "steps": [{ "stage": "plan", "role": "dev-architect" }] }))).await;
    assert_eq!((&snap["gate"], &snap["rev"], &snap["status"]), (&json!("plan_approval"), &json!(2), &json!("proposed")), "{snap}");
    let sid = snap["session_id"].clone();
    assert_eq!(r.start("dev", 1).await.0, StatusCode::CONFLICT, "chưa duyệt thì chưa chạy");
    let (_, ok) = r.act(&sid, "approve").await;
    assert_eq!((&ok["status"], &ok["rev"], &ok["gate"]), (&json!("active"), &json!(3), &Value::Null));
    r.milestones().await;
    let (_, dev) = r.start("dev", 1).await;
    assert_eq!(r.start("qc", 1).await.0, StatusCode::CONFLICT, "dev còn chạy");
    r.finish(&dev, 0, "xong").await;
    let (_, qc) = r.start("qc", 1).await;
    assert_eq!(r.finish(&qc, 2, "lỗi A, B").await["status"], "active");
    assert_eq!(r.round(2, 1, "lỗi B").await["status"], "active");
    let stop = r.round(3, 1, "lỗi C").await;
    assert_eq!((&stop["status"], &stop["gate"], &stop["round"]), (&json!("waiting_po"), &json!("round_limit"), &json!(3)));
    assert_eq!(r.start("dev", 4).await.0, StatusCode::CONFLICT);
    assert_eq!(r.internal("gate", json!({ "gate": null })).await.0, StatusCode::CONFLICT, "agent không tự qua cổng");
    let (_, more) = r.act(&sid, "extend").await;
    assert_eq!((&more["status"], &more["max_rounds"]), (&json!("active"), &json!(4)));
    assert_eq!(r.round(4, 1, "lỗi D").await["gate"], "round_limit");
    let (_, done) = r.act(&sid, "accept").await;
    assert_eq!((&done["status"], &done["stop_reason"], &done["gate"]), (&json!("active"), &json!("accepted_with_defects"), &Value::Null));
    assert!(done["deliver_approved_at"].is_i64(), "{done}");
    assert_eq!(r.internal("gate", json!({ "status": "done" })).await.0, StatusCode::OK);
    assert_eq!(r.act(&sid, "abort").await.0, StatusCode::CONFLICT);
}

#[tokio::test]
async fn repeated_defects_restart_idle_finish_and_evidence() {
    let r = rig().await;
    let sid = r.approved().await;
    r.round(1, 1, "test_x hỏng").await;
    let stop = r.round(2, 1, "test_x hỏng").await;
    assert_eq!((&stop["gate"], &stop["stop_reason"]), (&json!("round_limit"), &json!("repeated_defects")));
    assert_eq!(r.act(&sid, "extend").await.0, StatusCode::OK);
    r.start("dev", 3).await;
    assert_eq!(r.app.db.run(repo::interrupt_running).await.unwrap(), 1);
    interrupt_thread(&r.st, "t").await;
    let (_, snap) = r.call(Method::GET, "/api/threads/t/factory", Value::Null).await;
    assert_eq!(snap["status"], "active", "factory không tự đóng theo lượt chat");
    let last = snap["steps"].as_array().unwrap().last().unwrap();
    assert!(last["status"] == "interrupted" && last["ended_at"].is_i64(), "{last}");
    let url = format!("/api/threads/t/factory/steps/{}/evidence", snap["steps"][1]["id"].as_str().unwrap());
    let (_, ev) = r.call(Method::GET, &url, Value::Null).await;
    assert_eq!((&ev["self_reported"], &ev["evidence"]["exit"]), (&json!(true), &json!(1)), "{ev}");
    assert!(snap["steps"][1].get("evidence").is_none() && snap["steps"][1]["has_evidence"] == true);
    let (run, ch) = ("r1", r.st.runs.create("r1", "t"));
    let (_, aborted) = r.act(&sid, "abort").await;
    assert_eq!((&aborted["status"], &aborted["stop_reason"]), (&json!("cancelled"), &json!("aborted_by_po")));
    let (replay, _, _) = r.st.runs.subscribe("t", run, None).unwrap();
    assert_eq!((replay[0].event.as_str(), &replay[0].data["rev"]), ("factory", &aborted["rev"]));
    ch.mark_finished();
}
