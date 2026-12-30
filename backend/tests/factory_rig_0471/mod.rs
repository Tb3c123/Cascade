//! Giàn thử 0.47.1: hai phòng Trao đổi (`goc`, `chat2`) cùng một cây mã.
use crate::factory_rig_0470::{po, Po};
use axum::http::StatusCode;
use serde_json::{json, Value};
use std::{fs, path::PathBuf, process::Command};

pub const PLAN: &str = ".ai/PLAN-demo.html";

pub fn repo(p: &Po) -> PathBuf { p.r.app.root.join("repo") }

pub async fn sql(p: &Po, batch: String) {
    p.r.app.db.run(move |c| Ok(c.execute_batch(&batch).unwrap())).await.unwrap();
}

pub async fn one<T: rusqlite::types::FromSql + Send + 'static>(p: &Po, query: &'static str) -> T {
    p.r.app.db.run(move |c| Ok(c.query_row(query, [], |r| r.get(0)).unwrap())).await.unwrap()
}

pub async fn setup() -> Po {
    let p = po().await;
    let dir = repo(&p);
    fs::create_dir_all(dir.join(".ai")).unwrap();
    fs::write(dir.join(PLAN), "<h1>Kế hoạch</h1>").unwrap();
    fs::write(dir.join("a.txt"), "a").unwrap();
    for args in [&["init", "-q", "-b", "main"][..], &["add", "a.txt"], &["commit", "-qm", "init"]] {
        let ok = Command::new("git").arg("-C").arg(&dir).args(["-c", "user.name=t", "-c", "user.email=t@localhost"])
            .args(args).status().unwrap().success();
        assert!(ok, "git {args:?}");
    }
    let path = dir.to_string_lossy().into_owned();
    sql(&p, format!("UPDATE threads SET workspace_id = 'ws', workspace_path = '{path}', pinned_at = 5 WHERE id = 'goc';
        INSERT INTO threads (id, title, workspace_id, workspace_path, created_at, updated_at)
          VALUES ('chat2', 'Khác', 'ws', '{path}', 1, 1);")).await;
    p
}

/// Đề xuất trên một phòng bất kỳ, trả mã phiên. Chữ tiếng Việt dài để ép gói chốt ý phải cắt.
pub async fn propose(p: &Po, thread: &str, plan_path: &str) -> String {
    let long = "đạt yêu cầu ".repeat(70);
    let list: Vec<Value> = (1..=6).map(|i| json!({ "id": format!("M{i}"), "title": "Mốc", "stage": "dev", "acceptance": long })).collect();
    let body = json!({ "thread_id": thread, "title": "Tách hai phòng", "goal": "mục tiêu đích ".repeat(100),
        "plan_path": plan_path, "milestones": list });
    let (code, out) = p.r.post("/internal/factory/propose", body).await;
    assert_eq!(code, StatusCode::OK, "{out}");
    out["session_id"].as_str().unwrap().to_string()
}

pub async fn dispatch(p: &Po, thread: &str, body: Value) -> (StatusCode, Value) {
    p.api("POST", &format!("/api/threads/{thread}/factory/dispatch"), Some(body)).await
}
