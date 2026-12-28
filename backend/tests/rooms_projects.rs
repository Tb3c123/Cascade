//! Teams 0.30: nhiều dự án theo phòng — hash, tên nhánh, map của Host, lưu trữ/xóa và nhận việc an toàn.
#[allow(dead_code)]
mod common;
#[allow(dead_code)]
#[path = "rooms_projects/support.rs"]
mod support;

use axum::http::StatusCode;
use cascade_server::rooms::git_target::{directive, GitTarget};
use common::new_test_app;
use serde_json::{json, Value};
use support::*;

fn git() -> GitTarget {
    GitTarget { git_repo_url: REPO.into(), git_base_branch: "main".into(), git_push_mode: "branch".into() }
}

#[test]
fn hash_without_project_matches_0_29_and_branches_differ_per_room() {
    let hash = |p: &str| git().content_hash("issue", "rm_abc123", "is_1", "Sửa form \"RSVP\"", "Dòng 1\nDòng 2", p);
    assert_eq!(hash(""), "b9a5487d4b4cca7162cf0e924924fe13167898ed05336471174cc5720a16166a");
    assert_ne!(hash(""), hash("pj_1"));
    let (a, b) = (directive(&git(), "rm_abc123", "WED-1", REPO), directive(&git(), "rm_def456", "WED-1", REPO));
    assert!(a.contains("`teams/abc123-wed-1`") && b.contains("`teams/def456-wed-1`"), "{a}{b}");
    assert!(directive(&git(), "rm_abc123", "ping-3", REPO).contains("`teams/abc123-ping-3`"));
    let none = GitTarget { git_repo_url: String::new(), ..git() };
    assert!(directive(&none, "rm_abc123", "WED-1", REPO).contains("KHÔNG push: chưa cấu hình kho Git"));
}

#[tokio::test]
async fn projects_are_host_only_archived_not_deleted_and_hide_host_workspace() {
    let app = new_test_app();
    let r = &app.router;
    let t = room(r).await;
    let url = format!("{}/projects", t.base);
    assert_eq!(call(r, "POST", &url, &t.peer, json!({ "name": "Web", "git_repo_url": REPO })).await.0, StatusCode::FORBIDDEN);
    assert_eq!(call(r, "POST", &url, &t.host, json!({ "name": "Web" })).await.0, StatusCode::BAD_REQUEST);
    let local = call(r, "POST", &url, &t.host, json!({ "name": "Nháp", "git_push_mode": "local" })).await;
    assert_eq!(local.0, StatusCode::CREATED, "{}", local.1);
    assert_eq!(call(r, "DELETE", &format!("{url}/{}", id(&local.1)), &t.host, json!({})).await.0, StatusCode::NO_CONTENT);

    let web = project(r, &t, "Web").await;
    let issue = issue(r, &t, &web).await;
    let one = format!("{url}/{web}");
    assert_eq!(call(r, "DELETE", &one, &t.host, json!({})).await.0, StatusCode::CONFLICT);
    let (_, snap) = call(r, "GET", &format!("{}/snapshot", t.base), &t.peer, json!({})).await;
    assert_eq!((snap["room"]["workspace_id"].clone(), snap["projects"][0]["id"].as_str()), (Value::Null, Some(web.as_str())), "{snap}");
    // Luồng giao Agent cũ không nhận Issue có dự án.
    let runs = format!("{}/issues/{}/runs", t.base, id(&issue));
    assert_eq!(call(r, "POST", &runs, &t.host, json!({ "agent_id": "ag_x" })).await.0, StatusCode::CONFLICT);

    let (st, out) = call(r, "PATCH", &one, &t.host, json!({ "archived": true })).await;
    assert!(st == StatusCode::OK && out["archived_at"].is_i64(), "{out}");
    let again = json!({ "title": "Mới", "project_id": web });
    assert_eq!(call(r, "POST", &format!("{}/issues", t.base), &t.host, again).await.0, StatusCode::CONFLICT);
    let hash = json!({ "expected_hash": issue_hash(&t, &issue, &git()) });
    assert_eq!(call(r, "POST", &claim_url(&t, &issue), &t.peer, hash).await.0, StatusCode::CONFLICT);
    assert_eq!(status_of(r, &t, &issue).await, "todo");
}

#[tokio::test]
async fn member_claim_requires_the_hash_of_what_is_current() {
    let app = new_test_app();
    let r = &app.router;
    let t = room(r).await;
    let (web, api) = (project(r, &t, "Web").await, project(r, &t, "Api").await);
    let issue = issue(r, &t, &web).await;
    let claim = claim_url(&t, &issue);
    let (st, out) = call(r, "POST", &claim, &t.peer, json!({})).await;
    assert!(st == StatusCode::CONFLICT && out.to_string().contains("cập nhật Cascade"), "{out}");
    let seen = json!({ "expected_hash": issue_hash(&t, &issue, &git()) });
    // Đổi Git của dự án giữa lúc xem và lúc nhận.
    let one = format!("{}/projects/{web}", t.base);
    call(r, "PATCH", &one, &t.host, json!({ "git_base_branch": "dev" })).await;
    assert_eq!(call(r, "POST", &claim, &t.peer, seen.clone()).await.0, StatusCode::CONFLICT);
    call(r, "PATCH", &one, &t.host, json!({ "git_base_branch": "main" })).await;
    // Đổi dự án của Issue.
    let patch = format!("{}/issues/{}", t.base, id(&issue));
    call(r, "PATCH", &patch, &t.host, json!({ "project_id": api })).await;
    assert_eq!(call(r, "POST", &claim, &t.peer, seen.clone()).await.0, StatusCode::CONFLICT);
    assert_eq!(status_of(r, &t, &issue).await, "todo");
    call(r, "PATCH", &patch, &t.host, json!({ "project_id": web })).await;

    let (st, won) = call(r, "POST", &claim, &t.peer, seen).await;
    assert_eq!(st, StatusCode::CREATED, "{won}");
    assert_eq!(won["git"]["git_repo_url"], REPO);
    let run = id(&won["run"]);
    let saved: String = app.db.run(move |c| {
        Ok(c.query_row("SELECT target_json FROM team_issue_runs WHERE id = ?1", [run], |r| r.get(0)).unwrap())
    }).await.unwrap();
    let saved: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!((saved["project_id"].as_str(), saved["project_name"].as_str(), saved["git_base_branch"].as_str()), (Some(web.as_str()), Some("Web"), Some("main")));
    assert_eq!(call(r, "PATCH", &patch, &t.peer, json!({ "project_id": api })).await.0, StatusCode::CONFLICT);
}

#[tokio::test]
async fn host_needs_a_local_map_before_claiming() {
    let app = new_test_app();
    let r = &app.router;
    let t = room(r).await;
    let web = project(r, &t, "Web").await;
    let issue = issue(r, &t, &web).await;
    let claim = claim_url(&t, &issue);
    let (st, out) = call(r, "POST", &claim, &t.host, json!({ "cli": "claude", "workspace_id": "homenas" })).await;
    assert!(st == StatusCode::CONFLICT && out.to_string().contains("chưa chọn thư mục"), "{out}");
    assert_eq!(status_of(r, &t, &issue).await, "todo");

    let map = |ws: &str| json!({ "room_id": t.room_id, "project_id": web, "workspace_id": ws });
    for bad in ["sandbox", "__root__", "khong-co"] {
        assert!(call(r, "PUT", "/api/rooms/local/projects", &t.host, map(bad)).await.0.is_client_error(), "{bad}");
    }
    assert_eq!(call(r, "PUT", "/api/rooms/local/projects", &t.peer, map("homenas")).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(call(r, "PUT", "/api/rooms/local/projects", &t.host, map("homenas")).await.0, StatusCode::NO_CONTENT);
    // `workspace_id` gửi kèm bị bỏ qua.
    let (st, won) = call(r, "POST", &claim, &t.host, json!({ "cli": "claude", "workspace_id": "sandbox" })).await;
    assert_eq!(st, StatusCode::CREATED, "{won}");
    let (_, thread) = call(r, "GET", &format!("/api/threads/{}", won["thread_id"].as_str().unwrap()), &t.host, json!({})).await;
    assert!(thread.to_string().to_ascii_lowercase().contains("\"workspace_id\":\"homenas\""), "{thread}");

    // Xóa phòng thì dọn map.
    call(r, "PUT", "/api/rooms/local/group", &t.host, json!({ "room_id": t.room_id, "group_label": "Cưới" })).await;
    assert_eq!(call(r, "DELETE", &t.base, &t.host, json!({})).await.0, StatusCode::NO_CONTENT);
    let (_, all) = call(r, "GET", "/api/rooms", &t.host, json!({})).await;
    assert_eq!((all["groups"].clone(), all["local_projects"].clone()), (json!([]), json!([])), "{all}");
}
