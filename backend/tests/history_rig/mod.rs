//! Dữ liệu dùng chung cho các test của kho lịch sử.
#![allow(dead_code)]
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::db::run_repo;
use cascade_server::{api::build_router, error::AppError, state::AppState};
use rusqlite::{params, Connection};
use serde_json::Value;

use crate::common::{new_test_app, send, TestApp};

pub struct Rig { pub app: TestApp, pub router: Router, pub token: String }

pub fn rig() -> Rig {
    let app = new_test_app();
    let state = AppState::new(app.config.clone(), app.db.clone());
    let token = state.internal_token.clone();
    Rig { router: build_router(state), app, token }
}

pub fn thread(c: &Connection, id: &str, ws: Option<&str>, remote: bool) {
    c.execute("INSERT INTO threads (id, title, workspace_id, is_remote_run, created_at, updated_at) VALUES (?1, ?1, ?2, ?3, 100, 100)",
        params![id, ws, remote]).unwrap();
}

/// Một lượt trọn vẹn đi qua đúng đường ghi thật; trả `seq` của tin người dùng.
pub fn turn(c: &Connection, id: &str, ask: &str, reply: &str) -> i64 {
    let (seq, mid, _) = run_repo::begin_turn(c, id, "run", ask, "claude", 200).unwrap();
    run_repo::finish_assistant_message(c, &mid, "claude", reply, "complete", 201).unwrap();
    seq
}

pub fn count(c: &Connection, sql: &str) -> i64 { c.query_row(sql, [], |r| r.get(0)).unwrap() }

impl Rig {
    pub async fn db<T: Send + 'static>(&self, f: impl FnOnce(&Connection) -> T + Send + 'static) -> T {
        self.app.db.run(move |c| Ok::<T, AppError>(f(c))).await.unwrap()
    }

    pub async fn post(&self, uri: &str, token: &str, body: Value) -> (StatusCode, Value) {
        let req = Request::post(uri).header(header::CONTENT_TYPE, "application/json").header("x-internal-token", token)
            .body(Body::from(body.to_string())).unwrap();
        let (code, _, body) = send(&self.router, req).await;
        (code, body)
    }

    pub async fn ask(&self, uri: &str, body: Value) -> Value {
        let (code, out) = self.post(uri, &self.token, body).await;
        assert_eq!(code, StatusCode::OK, "{out}");
        out
    }

    /// `ref` của các kết quả tìm.
    pub async fn refs(&self, body: Value) -> Vec<String> {
        let out = self.ask("/internal/history/search", body).await;
        out["items"].as_array().unwrap().iter().map(|i| i["ref"].as_str().unwrap().to_string()).collect()
    }
}
