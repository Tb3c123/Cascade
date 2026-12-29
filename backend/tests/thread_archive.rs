//! Cất kho hội thoại và việc gỡ workspace ảo `__root__`.
mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::db::{run_repo, worker_repo::find_thread_by_workspace_role};
use cascade_server::workspace::discovery::discover_projects;
use common::{new_test_app, send, setup_active_session, TestApp};
use serde_json::{json, Value};

struct Api { app: TestApp, cookie: String, csrf: String }

impl Api {
    async fn call(&self, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
        let req = Request::builder().method(method).uri(uri).header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &self.cookie).header("x-csrf-token", &self.csrf).body(Body::from(body.to_string())).unwrap();
        let (code, _, body) = send(&self.app.router, req).await;
        (code, body)
    }

    async fn archive(&self, id: &str, on: bool) -> (StatusCode, Value) {
        self.call("PUT", &format!("/api/threads/{id}/archive"), json!({ "archived": on })).await
    }

    async fn ids(&self, scope: &str, key: &str) -> Vec<String> {
        let (code, body) = self.call("GET", &format!("/api/threads?scope={scope}"), Value::Null).await;
        assert_eq!(code, StatusCode::OK, "{body}");
        body[key].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap().to_string()).collect()
    }

    async fn sql(&self, sql: String) {
        self.app.db.run(move |c| { c.execute_batch(&sql).unwrap(); Ok(()) }).await.unwrap();
    }

    async fn found(&self) -> Option<String> {
        self.app.db.run(|c| find_thread_by_workspace_role(c, "cascade", "dev-backend", "")).await.unwrap().map(|t| t.id)
    }
}

async fn setup() -> (Api, String) {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let api = Api { app, cookie, csrf };
    let (code, t) = api.call("POST", "/api/threads", json!({ "title": "Cất", "workspace_id": "cascade", "agent_role": "dev-backend" })).await;
    assert_eq!(code, StatusCode::CREATED, "{t}");
    let id = t["id"].as_str().unwrap().to_string();
    (api, id)
}

#[tokio::test]
async fn archive_hides_keeps_pin_and_a_new_turn_reopens() {
    let (api, id) = setup().await;
    api.call("PUT", &format!("/api/threads/{id}/pin"), json!({ "pinned": true })).await;
    let before = api.call("GET", &format!("/api/threads/{id}"), Value::Null).await.1["thread"].clone();

    let (code, out) = api.archive(&id, true).await;
    assert!(code == StatusCode::OK && out["id"] == id.as_str() && out["archived_at"].is_i64(), "{out}");
    assert!(api.ids("personal", "items").await.is_empty() && api.ids("personal", "pinned").await.is_empty());
    assert_eq!(api.ids("archived", "items").await, [id.clone()]);
    assert!(api.ids("archived", "pinned").await.is_empty());
    let after = api.call("GET", &format!("/api/threads/{id}"), Value::Null).await.1["thread"].clone();
    assert_eq!((&after["updated_at"], &after["pinned_at"]), (&before["updated_at"], &before["pinned_at"]));
    assert_eq!(api.found().await, None, "điều phối không dùng chat đã cất");

    let tid = id.clone();
    api.app.db.run(move |c| run_repo::begin_turn(c, &tid, "run_1", "chạy lại", "claude", 9)).await.unwrap();
    assert_eq!(api.ids("personal", "items").await, [id.clone()]);
    assert!(api.ids("archived", "items").await.is_empty());
    assert_eq!(api.found().await, Some(id.clone()));

    let (code, out) = api.archive(&id, true).await;
    assert_eq!(code, StatusCode::CONFLICT, "đang chạy: {out}");
    api.sql("UPDATE messages SET status = 'complete'".into()).await;
    assert_eq!(api.archive(&id, true).await.0, StatusCode::OK);
    let (code, out) = api.archive(&id, false).await;
    assert!(code == StatusCode::OK && out["archived_at"].is_null(), "{out}");
}

#[tokio::test]
async fn archive_rejects_preparing_worktree_team_chat_and_unknown_id() {
    let (api, id) = setup().await;
    api.sql(format!("INSERT INTO thread_worktrees (thread_id, repo_path, path, branch, base_ref, created_at, state)
        VALUES ('{id}', '/tmp/r', '/tmp/w', 'b', 'main', 0, 'preparing')")).await;
    assert_eq!(api.archive(&id, true).await.0, StatusCode::CONFLICT);
    api.sql(format!("DELETE FROM thread_worktrees; UPDATE threads SET kind = 'team_issue' WHERE id = '{id}'")).await;
    assert_eq!(api.archive(&id, true).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(api.archive("thr_khong_co", true).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn root_workspace_is_gone_but_old_chats_stay_usable() {
    let (api, id) = setup().await;
    let found = discover_projects(&api.app.config.workspace_root).unwrap();
    assert!(!found.is_empty() && found.iter().all(|w| w.id != "__root__" && w.kind != "root"), "{found:?}");
    api.sql(format!("UPDATE threads SET workspace_id = '__root__' WHERE id = '{id}'")).await;
    assert_eq!(api.call("GET", &format!("/api/threads/{id}"), Value::Null).await.0, StatusCode::OK);
    let (code, out) = api.call("DELETE", &format!("/api/threads/{id}?cleanup_native=false"), Value::Null).await;
    assert_eq!(code, StatusCode::OK, "{out}");
}
