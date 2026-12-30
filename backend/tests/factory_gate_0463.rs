//! 0.46.3: cổng `pre_commit` chỉ PO mở, tóm tắt cho Kanboard và tên nhánh ở tab Review.
mod common;
mod delegate_rig;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::factory::{repo, state, summary, write};
use cascade_server::worktree::store::{self, Worktree};
use common::{send, setup_active_session};
use delegate_rig::{rig, Rig};
use serde_json::{json, Value};

async fn gate(r: &Rig, mut body: Value) -> (StatusCode, Value) {
    body["thread_id"] = json!("goc");
    r.post("/internal/factory/gate", body).await
}

#[tokio::test]
async fn only_the_po_passes_the_pre_commit_gate() {
    let r = rig().await;
    r.app.db.run(|c| {
        write::create(c, "goc", "API", "", None, 1)?;
        state::act(c, &repo::get_latest(c, "goc")?.unwrap(), "approve", 2)
    }).await.unwrap();
    assert_eq!(gate(&r, json!({ "status": "done" })).await.0, StatusCode::CONFLICT, "agent không tự chốt");
    r.app.db.run(|c| {
        let id = repo::get_latest(c, "goc")?.unwrap().session_id;
        c.execute("INSERT INTO crew_steps (id, session_id, seq, stage, role, permission, worker_id, status, started_at)
            VALUES ('q', ?1, 1, 'qc', 'dev-qa-tester', 'verify', 'w', 'done', 1)", [&id]).unwrap();
        Ok(())
    }).await.unwrap();
    let (_, snap) = gate(&r, json!({ "gate": "pre_commit" })).await;
    assert_eq!(snap["status"], "waiting_po");
    for body in [json!({ "gate": null }), json!({ "status": "done" }), json!({ "gate": "round_limit" })] {
        assert_eq!(gate(&r, body.clone()).await.0, StatusCode::CONFLICT, "{body}");
    }
    assert_eq!(gate(&r, json!({ "gate": "pre_commit" })).await.0, StatusCode::OK);
    r.open_gate();
    assert_eq!(r.delegate(json!({ "role": "dev-backend", "async": false })).await.0, StatusCode::CONFLICT);
    assert_eq!(r.spawned(), 0);
    let (_, snap) = gate(&r, json!({ "status": "cancelled" })).await;
    assert_eq!(snap["status"], "cancelled");
}

#[tokio::test]
async fn kanboard_summaries_only_count_factory_sessions() {
    let r = rig().await;
    let map = r.app.db.run(|c| {
        c.execute_batch("UPDATE threads SET kanboard_project_id = 6, kanboard_task_id = 9 WHERE id = 'goc';
            UPDATE threads SET kanboard_project_id = 6, kanboard_task_id = 10 WHERE id = 'dich';
            INSERT INTO crew_sessions (id, thread_id, title, mode, created_at, updated_at) VALUES ('cu', 'dich', 'Cũ', 'crew', 1, 1);").unwrap();
        let id = write::create(c, "goc", "API", "", None, 1)?;
        state::act(c, &repo::get(c, &id)?, "approve", 2)?;
        c.execute("UPDATE crew_sessions SET gate = 'pre_commit' WHERE id = ?1", [&id]).unwrap();
        c.execute("INSERT INTO crew_steps (id, session_id, seq, round_no, stage, role, status, started_at)
            VALUES ('p1', ?1, 1, 2, 'dev', 'dev-backend', 'running', 1)", [&id]).unwrap();
        summary::latest_by_task(c, 6)
    }).await.unwrap();
    assert!(map.get("10").is_none(), "{map}");
    let s = &map["9"];
    assert_eq!((&s["status"], &s["gate"], &s["round"], &s["max_rounds"], &s["running_count"], &s["title"]),
        (&json!("waiting_po"), &json!("pre_commit"), &json!(2), &json!(3), &json!(1), &json!("API")), "{map}");
}

#[tokio::test]
async fn diff_reports_the_branch_of_a_worktree_chat() {
    let r = rig().await;
    let path = r.app.root.join("repo").to_string_lossy().into_owned();
    r.app.db.run(move |c| store::insert(c, &Worktree { thread_id: "goc".into(), repo_path: path.clone(), path,
        branch: "cascade/api".into(), base_ref: "main".into() }, 1)).await.unwrap();
    let (cookie, _, _) = setup_active_session(&r.router).await;
    for (thread, branch) in [("goc", json!("cascade/api")), ("dich", Value::Null)] {
        let req = Request::get(format!("/api/git/diff?thread_id={thread}")).header(header::COOKIE, &cookie)
            .body(Body::empty()).unwrap();
        let (code, _, out) = send(&r.router, req).await;
        assert_eq!((code, &out["branch"], &out["has_branch"]), (StatusCode::OK, &branch, &json!(!branch.is_null())), "{out}");
    }
}
