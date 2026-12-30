//! 0.46.3: `delegate_to_cli` tự mở/đóng bước Factory trên cả hai đường chạy.
mod common;
mod delegate_rig;
use axum::http::StatusCode;
use cascade_server::factory::{interrupt_thread, repo, state, write, FactorySnapshot};
use delegate_rig::{rig, Rig};
use serde_json::{json, Value};

async fn propose(r: &Rig) -> String {
    r.app.db.run(|c| write::create(c, "goc", "API", "", None, 1)).await.unwrap()
}

async fn approve(r: &Rig) {
    r.app.db.run(|c| state::act(c, &repo::get_latest(c, "goc")?.unwrap(), "approve", 2)).await.unwrap();
}

async fn snap(r: &Rig) -> FactorySnapshot {
    r.app.db.run(|c| repo::get_latest(c, "goc")).await.unwrap().unwrap()
}

async fn sync(r: &Rig, role: &str, ws: &str) -> (StatusCode, Value) {
    r.delegate(json!({ "role": role, "workspace_id": ws, "async": false })).await
}

#[tokio::test]
async fn unapproved_plan_is_refused_without_spawning() {
    let r = rig().await;
    propose(&r).await;
    r.open_gate();
    for ws in ["", "ws"] {
        assert_eq!(sync(&r, "dev-backend", ws).await.0, StatusCode::CONFLICT);
    }
    assert_eq!((r.spawned(), snap(&r).await.steps.len()), (0, 0));
    // Tầng Plan vẫn được chạy khi kế hoạch còn chờ duyệt.
    assert_eq!(sync(&r, "dev-architect", "").await.0, StatusCode::OK);
    assert_eq!(snap(&r).await.steps[0].stage, "plan");
}

#[tokio::test]
async fn both_paths_close_dev_steps_and_qc_waits_for_the_lead() {
    let r = rig().await;
    propose(&r).await;
    approve(&r).await;
    r.open_gate();
    assert_eq!(sync(&r, "dev-backend", "").await.0, StatusCode::OK);
    // Dây chuyền đang mở thì không tái sử dụng Thread cùng vai.
    let (code, out) = sync(&r, "dev-backend", "ws").await;
    assert_eq!((code, out.get("target_thread_id")), (StatusCode::OK, None), "{out}");
    let s = snap(&r).await;
    for step in &s.steps {
        assert_eq!((step.status.as_str(), step.stage.as_str(), step.cli.as_str()), ("done", "dev", "claude"), "{step:?}");
        assert!(step.ended_at.is_some() && step.worker_id.is_some() && step.summary == "xong", "{step:?}");
    }
    let (_, out) = sync(&r, "dev-qa", "").await;
    let qc = snap(&r).await.steps.pop().unwrap();
    assert_eq!((qc.stage.as_str(), qc.status.as_str(), &out["step_id"]), ("qc", "running", &json!(qc.id)), "{out}");
    let body = json!({ "thread_id": "goc", "step_id": qc.id, "status": "done", "defects": 2, "summary": "lỗi A" });
    assert_eq!(r.post("/internal/factory/step", body).await.0, StatusCode::OK);
    // Dev chạy lại sau QC còn lỗi thì sang vòng 2, hai worker cùng một vòng.
    sync(&r, "dev-backend", "").await;
    sync(&r, "dev-frontend", "").await;
    let s = snap(&r).await;
    assert_eq!((s.round, s.steps[3].round_no, s.steps[4].round_no), (2, 2, 2));
    let (_, status) = r.post("/internal/factory/status", json!({ "thread_id": "goc" })).await;
    assert_eq!((&status["round"], &status["session_id"]), (&json!(2), &json!(s.session_id)));
}

#[tokio::test]
async fn end_of_turn_interrupts_running_steps_for_good() {
    let r = rig().await;
    propose(&r).await;
    approve(&r).await;
    let (job, _) = r.start(json!({ "role": "dev-backend" })).await;
    assert_eq!(snap(&r).await.steps[0].status, "running");
    interrupt_thread(&r.st, "goc").await;
    r.open_gate();
    r.wait(&[&job]).await;
    assert_eq!(snap(&r).await.steps[0].status, "interrupted");
    let (replay, _, _) = r.st.runs.subscribe("goc", "r", None).unwrap();
    assert!(replay.iter().filter(|e| e.event == "factory").count() >= 2);
}

#[tokio::test]
async fn closed_session_leaves_delegation_untouched() {
    let r = rig().await;
    propose(&r).await;
    r.app.db.run(|c| state::act(c, &repo::get_latest(c, "goc")?.unwrap(), "abort", 2)).await.unwrap();
    r.open_gate();
    let (code, out) = sync(&r, "dev-backend", "").await;
    assert_eq!((code, &out["ok"]), (StatusCode::OK, &json!(true)), "{out}");
    assert!(snap(&r).await.steps.is_empty());
}
