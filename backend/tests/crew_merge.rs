mod common;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use common::{new_test_app, send, setup_active_session};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args)
        .current_dir(dir).output().unwrap().status.success();
    assert!(ok, "git {args:?}");
}

fn commit(dir: &Path, text: &str) {
    fs::write(dir.join("a.txt"), text).unwrap();
    git(dir, &["add", "a.txt"]);
    git(dir, &["commit", "-qm", text]);
}

#[tokio::test]
async fn merges_only_seat_branches_and_reports_conflicts() {
    let app = new_test_app();
    let repo = app.root.join("repo");
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-qb", "main"]);
    git(&repo, &["config", "user.name", "t"]);
    git(&repo, &["config", "user.email", "t@t"]);
    commit(&repo, "goc");
    for (branch, text) in [("seat-a", "a"), ("seat-b", "b")] {
        git(&repo, &["checkout", "-qb", branch, "main"]);
        commit(&repo, text);
    }
    git(&repo, &["checkout", "-q", "main"]);
    let dir = repo.to_string_lossy().into_owned();
    app.db.run(move |c| {
        c.execute("INSERT INTO threads (id,title,workspace_path,created_at,updated_at) VALUES ('t','L',?1,0,0)", [dir]).unwrap();
        Ok(())
    }).await.unwrap();
    let router = app.router.clone();
    let (cookie, csrf, _) = setup_active_session(&router).await;
    let post = |what: &str, body: Value| Request::post(format!("/api/threads/t/crew/{what}"))
        .header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf).body(Body::from(body.to_string())).unwrap();
    let plan = json!({ "title": "Gộp", "members": [
        { "role": "backend", "cli": "claude", "worktree_branch": "seat-a" },
        { "role": "frontend", "cli": "agy", "worktree_branch": "seat-b" }] });
    assert_eq!(send(&router, post("propose", plan)).await.0, StatusCode::OK);

    assert_eq!(send(&router, post("merge", json!({}))).await.0, StatusCode::BAD_REQUEST, "hai nhánh phải chọn");
    assert_eq!(send(&router, post("merge", json!({ "branch": "main" }))).await.0, StatusCode::BAD_REQUEST);
    let (_, _, first) = send(&router, post("merge", json!({ "branch": "seat-a" }))).await;
    assert_eq!((&first["ok"], &first["merged"]), (&json!(true), &json!(true)), "{first}");
    let (_, _, again) = send(&router, post("merge", json!({ "branch": "seat-a" }))).await;
    assert_eq!((&again["ok"], &again["merged"]), (&json!(true), &json!(false)));
    let (_, _, clash) = send(&router, post("merge", json!({ "branch": "seat-b" }))).await;
    assert_eq!((&clash["ok"], &clash["conflicts"]), (&json!(false), &json!(["a.txt"])), "{clash}");
    assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "a");
}
