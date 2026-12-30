//! Giàn thử cho `delegate_async`: CLI giả, một lượt Lead đang chạy và một Thread vai trò.
#![allow(dead_code)]
use crate::common::{new_test_app, send, TestApp};
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::api::build_router;
use cascade_server::state::AppState;
use serde_json::{json, Value};
use std::{fs, os::unix::fs::PermissionsExt, time::Duration};

/// CLI giả: đánh dấu đã chạy rồi chờ tệp `mo` mới trả lời, nên hai dấu khi chưa `mo` là chạy chồng nhau.
const FAKE_CLAUDE: &str = r#"#!/bin/sh
case "$*" in */usage*) exit 1;; esac
dir=$(dirname "$0")
touch "$dir/chay.$$"
printf '%s\n' "$*" >> "$dir/args"
i=0
while [ ! -f "$dir/mo" ] && [ $i -lt 400 ]; do sleep 0.05; i=$((i+1)); done
echo '{"type":"stream_event","event":{"delta":{"text":"xong"}}}'
"#;

pub struct Rig {
    pub app: TestApp,
    pub st: AppState,
    pub router: Router,
}

pub async fn rig() -> Rig {
    let app = new_test_app();
    let bin = app.root.join("claude-gia");
    fs::write(&bin, FAKE_CLAUDE).unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    for dir in ["repo/.git", "repo/backend", "repo/frontend"] {
        fs::create_dir_all(app.root.join(dir)).unwrap();
    }
    let mut cfg = app.config.clone();
    cfg.claude_bin = bin.to_string_lossy().into_owned();
    app.db.run(|c| Ok(c.execute_batch("INSERT INTO threads (id, title, created_at, updated_at) VALUES ('goc', 'Lead', 1, 1);
        INSERT INTO threads (id, title, workspace_id, agent_role, created_at, updated_at) VALUES ('dich', 'BE', 'ws', 'dev-backend', 1, 1);
        INSERT INTO messages (id, thread_id, seq, run_id, role, content, status, created_at)
          VALUES ('m1', 'goc', 1, 'r', 'assistant', '', 'streaming', 1);").unwrap())).await.unwrap();
    let st = AppState::new(cfg, app.db.clone());
    st.runs.create("r", "goc");
    Rig { router: build_router(st.clone()), app, st }
}

impl Rig {
    pub async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        let req = Request::post(path).header(header::CONTENT_TYPE, "application/json")
            .header("x-internal-token", &self.st.internal_token).body(Body::from(body.to_string())).unwrap();
        let (code, _, out) = send(&self.router, req).await;
        (code, out)
    }
    pub async fn delegate(&self, extra: Value) -> (StatusCode, Value) {
        let mut body = json!({ "cli": "claude", "role": "dev-qa", "prompt": "x", "model": "sonnet", "thread_id": "goc",
            "run_id": "r", "message_id": "m1", "cwd": self.app.root.join("repo"), "async": true });
        body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        self.post("/internal/delegate", body).await
    }
    /// Giao một job song song, trả `(job_id, worker_id)`.
    pub async fn start(&self, extra: Value) -> (String, String) {
        let (code, out) = self.delegate(extra).await;
        assert_eq!(code, StatusCode::OK, "{out}");
        (out["job_id"].as_str().unwrap().into(), out["worker_id"].as_str().unwrap().into())
    }
    pub async fn wait(&self, ids: &[&str]) -> Vec<Value> {
        let body = json!({ "job_ids": ids, "thread_id": "goc", "wait_secs": 10 });
        self.post("/internal/delegate/wait", body).await.1["jobs"].as_array().unwrap().clone()
    }
    pub async fn cancel(&self, job_id: &str) -> (StatusCode, Value) {
        self.post("/internal/delegate/cancel", json!({ "job_id": job_id, "thread_id": "goc" })).await
    }
    /// Số tiến trình CLI đã được spawn.
    pub fn spawned(&self) -> usize {
        fs::read_dir(&self.app.root).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("chay.")).count()
    }
    pub async fn until_spawned(&self, n: usize) {
        let ready = async {
            while self.spawned() < n {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(8), ready).await.expect("CLI chưa chạy");
    }
    pub fn card(&self, worker_id: &str) -> Value {
        self.st.runs.get("r").unwrap().snapshot_workers().into_iter().find(|w| w["worker_id"] == worker_id).unwrap()
    }
    pub fn open_gate(&self) {
        fs::write(self.app.root.join("mo"), "").unwrap();
    }
}
