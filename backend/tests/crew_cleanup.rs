mod common;
use cascade_server::api::integrations::crew_bridge::auto_finish_if_idle;
use cascade_server::auth::unix_now;
use cascade_server::db::crew_repo::{self, CrewSnapshot, MemberPatch, PlanInput};
use cascade_server::db::Db;
use cascade_server::state::AppState;
use common::new_test_app;
use serde_json::json;

async fn propose(db: &Db, thread: &'static str, at: i64) {
    db.run(move |c| {
        c.execute("INSERT INTO threads (id, title, created_at, updated_at) VALUES (?1, 'L', 1, 1)", [thread]).unwrap();
        let plan: PlanInput = serde_json::from_value(json!({ "title": "API", "members": [
            { "name": "Marcus", "role": "dev-backend", "cli": "claude" },
            { "name": "Sophia", "role": "dev-frontend", "cli": "codex" }] })).unwrap();
        crew_repo::propose(c, thread, plan, at)
    }).await.unwrap();
}

async fn snap(db: &Db, thread: &'static str) -> CrewSnapshot {
    db.run(move |c| crew_repo::get_latest(c, thread)).await.unwrap().unwrap()
}

/// Kích hoạt phiên rồi đặt trạng thái cho từng ghế.
async fn activate(db: &Db, thread: &'static str, seats: &'static [(&'static str, &'static str)]) {
    let sid = snap(db, thread).await.session.id;
    db.run(move |c| {
        crew_repo::set_status(c, thread, &sid, "active", unix_now())?;
        for (name, state) in seats {
            let patch = MemberPatch { state: Some((*state).into()), cli: None, worktree_branch: None, thinking_summary: None };
            crew_repo::update_member(c, &sid, name, patch, unix_now())?;
        }
        Ok(())
    }).await.unwrap();
}

#[tokio::test]
async fn auto_finish_closes_only_used_idle_sessions() {
    let app = new_test_app();
    let st = AppState::new(app.config.clone(), app.db.clone());
    for thread in ["xong", "ban", "moi"] {
        propose(&app.db, thread, unix_now()).await;
    }
    activate(&app.db, "xong", &[("Marcus", "done")]).await;
    activate(&app.db, "ban", &[("Marcus", "done"), ("Sophia", "working")]).await;
    activate(&app.db, "moi", &[]).await;
    for (thread, want) in [("xong", "done"), ("ban", "active"), ("moi", "active")] {
        auto_finish_if_idle(&st, thread).await;
        assert_eq!(snap(&app.db, thread).await.session.status, want, "{thread}");
    }
    auto_finish_if_idle(&st, "").await;
}

#[tokio::test]
async fn stale_proposal_is_cancelled_on_read() {
    let app = new_test_app();
    propose(&app.db, "cu", unix_now() - 2 * 3600 - 60).await;
    propose(&app.db, "moi", unix_now() - 3600).await;
    assert_eq!(snap(&app.db, "cu").await.session.status, "cancelled");
    assert_eq!(snap(&app.db, "moi").await.session.status, "proposed");
    let stored: String = app.db.run(|c| {
        Ok(c.query_row("SELECT status FROM crew_sessions WHERE thread_id = 'cu'", [], |r| r.get(0)).unwrap())
    }).await.unwrap();
    assert_eq!(stored, "cancelled");
}
