//! 0.47.0: QC worker thật trước `pre_commit`, PO bấm Deliver rồi agent mới được chốt.
mod common;
mod delegate_rig;
mod factory_rig_0470;
use axum::http::StatusCode;
use factory_rig_0470::{milestone, po, Po};
use serde_json::{json, Value};

async fn pre_commit(p: &Po) -> (StatusCode, Value) {
    p.internal("gate", json!({ "gate": "pre_commit" })).await
}

#[tokio::test]
async fn qc_must_be_a_real_verify_worker_then_po_delivers() {
    let p = po().await;
    let skill = p.r.app.config.shared_dir.join("dev_skills/webapp-testing");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "# test").unwrap();
    let sid = p.approved(json!([milestone("M1", "dev"), milestone("M2", "qc"), milestone("M3", "deliver")])).await;

    assert_eq!(p.sync("dev-qa").await.0, StatusCode::CONFLICT, "mốc dev chưa xong");
    assert_eq!(p.sync("docs").await.0, StatusCode::CONFLICT, "PO chưa cho Deliver");
    assert_eq!(p.r.spawned(), 0);
    assert_eq!(p.sync("dev-backend").await.0, StatusCode::OK);
    p.done("M1").await;

    // Bước QC tự khai không có worker thật, kể cả khi gửi kèm `worker_id` và quyền.
    let fake = json!({ "stage": "qc", "role": "dev-qa-tester", "status": "done", "worker_id": "w", "permission": "verify" });
    assert_eq!(p.internal("step", fake).await.0, StatusCode::OK);
    p.done("M2").await;
    let (code, out) = pre_commit(&p).await;
    assert_eq!(code, StatusCode::CONFLICT, "{out}");
    assert!(out.to_string().contains("worker QC"), "{out}");

    let (_, out) = p.sync("dev-qa").await;
    let args = std::fs::read_to_string(p.r.app.root.join("args")).unwrap();
    assert!(args.contains("Edit,Write,NotebookEdit") && args.contains("webapp-testing/SKILL.md"), "{args}");
    let report = json!({ "step_id": out["step_id"], "status": "done", "defects": 0, "summary": "đạt" });
    let (code, snap) = p.internal("step", report).await;
    assert_eq!((code, &snap["steps"][2]["permission"]), (StatusCode::OK, &json!("verify")), "{snap}");

    assert_eq!(pre_commit(&p).await.0, StatusCode::OK);
    let done = json!({ "status": "done" });
    assert_eq!(p.internal("gate", done.clone()).await.0, StatusCode::CONFLICT, "chưa bấm Deliver");
    let (_, ok) = p.act(&sid, "deliver").await;
    assert_eq!((&ok["status"], &ok["gate"], &ok["plan"]["milestones"][2]["status"]),
        (&json!("active"), &Value::Null, &json!("in_progress")), "{ok}");
    assert!(ok["deliver_approved_at"].is_i64(), "{ok}");
    assert_eq!(p.sync("docs").await.0, StatusCode::OK);
    assert_eq!(p.done("M3").await.0, StatusCode::OK);
    let (code, end) = p.internal("gate", done).await;
    assert_eq!((code, &end["status"]), (StatusCode::OK, &json!("done")), "{end}");
}

#[tokio::test]
async fn pre_commit_waits_for_milestones_and_a_running_qc_cannot_pass() {
    let p = po().await;
    p.approved(json!([milestone("M1", "qc"), milestone("M2", "dev")])).await;
    let (code, out) = pre_commit(&p).await;
    assert_eq!(code, StatusCode::CONFLICT);
    assert!(out.to_string().contains("M1"), "{out}");
    std::fs::remove_file(p.r.app.root.join("mo")).unwrap();
    p.r.start(json!({ "role": "dev-qa" })).await;
    let (_, snap) = p.internal("status", json!({})).await;
    let early = json!({ "step_id": snap["steps"][0]["id"], "status": "done", "defects": 0 });
    assert_eq!(p.internal("step", early).await.0, StatusCode::CONFLICT, "worker còn chạy");
    p.r.open_gate();
}
