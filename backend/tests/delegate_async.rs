mod common;
mod delegate_rig;
use axum::http::StatusCode;
use cascade_server::api::integrations::delegate_jobs::LOST_JOB;
use delegate_rig::rig;
use serde_json::json;
use std::time::Duration;

#[tokio::test]
async fn two_async_jobs_overlap_and_return_results() {
    let r = rig().await;
    let (a, wa) = r.start(json!({ "scope": ["backend/"] })).await;
    let (b, wb) = r.start(json!({ "scope": ["frontend/"] })).await;
    assert_eq!((&r.card(&wa)["status"], &r.card(&wb)["status"]), (&json!("running"), &json!("running")));
    r.until_spawned(2).await;
    r.open_gate();
    for job in r.wait(&[&a, &b]).await {
        assert_eq!((&job["status"], &job["ok"], &job["text"]), (&json!("done"), &json!(true), &json!("xong")), "{job}");
    }
    assert_eq!(r.card(&wa)["status"], "done");
}

#[tokio::test]
async fn overlapping_scope_is_rejected_until_the_writer_finishes() {
    let r = rig().await;
    let (all, _) = r.start(json!({})).await;
    assert_eq!(r.delegate(json!({ "scope": ["backend/"] })).await.0, StatusCode::CONFLICT);
    assert_eq!(r.delegate(json!({ "async": false, "scope": ["frontend"] })).await.0, StatusCode::CONFLICT);
    assert_eq!(r.delegate(json!({ "scope": ["../x"] })).await.0, StatusCode::BAD_REQUEST);
    let (reader, _) = r.start(json!({ "scope": [] })).await;
    r.open_gate();
    r.wait(&[&all, &reader]).await;
    let (next, _) = r.start(json!({ "scope": ["backend/"] })).await;
    assert_eq!(r.wait(&[&next]).await[0]["status"], "done");
}

#[tokio::test]
async fn cancel_and_stop_reach_queued_jobs_without_spawning() {
    let r = rig().await;
    let read_only = json!({ "scope": [] });
    let (a, _) = r.start(read_only.clone()).await;
    let (b, _) = r.start(read_only.clone()).await;
    r.until_spawned(2).await;
    let (queued, worker) = r.start(read_only.clone()).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(r.spawned(), 2, "tối đa 2 worker mỗi CLI");
    assert_eq!(r.cancel(&queued).await.1["status"], "cancelled");
    assert_eq!(r.card(&worker)["status"], "cancelled");
    let (last, _) = r.start(read_only).await;
    r.st.runs.stop("goc", "r");
    for job in r.wait(&[&a, &b, &last]).await {
        assert_eq!(job["status"], "cancelled", "{job}");
    }
    assert_eq!(r.spawned(), 2);
}

#[tokio::test]
async fn route_error_still_closes_card_and_finished_run_is_refused() {
    let r = rig().await;
    let (job, worker) = r.start(json!({ "cli": "agy" })).await;
    let out = r.wait(&[&job]).await.remove(0);
    assert!(out["status"] == "error" && out["text"].as_str().unwrap().contains("claude hoặc codex"), "{out}");
    assert_eq!(r.card(&worker)["status"], "error");
    // `auto` không còn CLI nào dùng được: thẻ vẫn phải mang tên CLI mà giao diện đọc lại được.
    let (job, worker) = r.start(json!({ "cli": "auto" })).await;
    r.open_gate();
    r.wait(&[&job]).await;
    assert_ne!(r.card(&worker)["cli"], "auto");
    r.st.runs.get("r").unwrap().mark_finished();
    assert_eq!(r.delegate(json!({})).await.0, StatusCode::CONFLICT);
}

#[tokio::test]
async fn sync_call_keeps_old_contract_and_unknown_jobs_are_lost() {
    let r = rig().await;
    r.open_gate();
    let (code, out) = r.delegate(json!({ "async": false })).await;
    assert_eq!((code, &out["ok"], &out["text"]), (StatusCode::OK, &json!(true), &json!("xong")), "{out}");
    assert!(out.get("job_id").is_none());
    let (job, _) = r.start(json!({})).await;
    let body = json!({ "job_ids": [job, "job_cu"], "thread_id": "khac" });
    for lost in r.post("/internal/delegate/wait", body).await.1["jobs"].as_array().unwrap() {
        assert_eq!((&lost["status"], &lost["text"]), (&json!("lost"), &json!(LOST_JOB)));
    }
    assert_eq!(r.cancel("job_cu").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn cancel_reaches_a_job_running_in_a_role_thread() {
    let r = rig().await;
    let (job, worker) = r.start(json!({ "role": "dev-backend", "workspace_id": "ws" })).await;
    r.until_spawned(1).await;
    let out = r.cancel(&job).await.1;
    assert_eq!((&out["status"], &out["target_thread_id"]), (&json!("cancelled"), &json!("dich")), "{out}");
    assert_eq!(r.card(&worker)["status"], "cancelled");
    let status = r.app.db.run(|c| Ok(c.query_row("SELECT status FROM messages WHERE thread_id = 'dich' AND role = 'assistant'",
        [], |row| row.get::<_, String>(0)).unwrap())).await.unwrap();
    assert_eq!(status, "cancelled");
}
