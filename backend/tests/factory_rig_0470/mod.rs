//! Giàn thử 0.47.0: PO thao tác qua REST có đăng nhập, agent qua route nội bộ.
#![allow(dead_code)]
use crate::common::{send, setup_active_session};
use crate::delegate_rig::{rig, Rig};
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use serde_json::{json, Value};

pub struct Po {
    pub r: Rig,
    cookie: String,
    csrf: String,
}

pub async fn po() -> Po {
    let r = rig().await;
    let (cookie, csrf, _) = setup_active_session(&r.router).await;
    r.open_gate();
    Po { r, cookie, csrf }
}

pub fn milestone(id: &str, stage: &str) -> Value {
    json!({ "id": id, "title": id, "stage": stage, "acceptance": "đạt" })
}

impl Po {
    pub async fn internal(&self, what: &str, mut body: Value) -> (StatusCode, Value) {
        body["thread_id"] = json!("goc");
        self.r.post(&format!("/internal/factory/{what}"), body).await
    }
    pub async fn propose(&self, goal: &str, milestones: Value) -> (StatusCode, Value) {
        self.internal("propose", json!({ "title": "API", "goal": goal, "milestones": milestones })).await
    }
    pub async fn act(&self, sid: &Value, action: &str) -> (StatusCode, Value) {
        let req = Request::post("/api/threads/goc/factory/action").header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &self.cookie).header("x-csrf-token", &self.csrf)
            .body(Body::from(json!({ "session_id": sid, "action": action }).to_string())).unwrap();
        let (code, _, out) = send(&self.r.router, req).await;
        (code, out)
    }
    /// Đề xuất rồi duyệt, trả mã phiên.
    pub async fn approved(&self, milestones: Value) -> Value {
        let (code, snap) = self.propose("Khóa mục tiêu phát hành", milestones).await;
        assert_eq!(code, StatusCode::OK, "{snap}");
        assert_eq!(self.act(&snap["session_id"], "approve").await.0, StatusCode::OK);
        snap["session_id"].clone()
    }
    pub async fn done(&self, id: &str) -> (StatusCode, Value) {
        self.internal("milestone", json!({ "milestone_id": id, "status": "done", "summary": "đạt" })).await
    }
    pub async fn sync(&self, role: &str) -> (StatusCode, Value) {
        self.r.delegate(json!({ "role": role, "async": false })).await
    }
}
impl Po {
    /// Gọi REST bất kỳ bằng phiên đăng nhập của PO.
    pub async fn api(&self, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
        let req = Request::builder().method(method).uri(uri).header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &self.cookie).header("x-csrf-token", &self.csrf)
            .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string()))).unwrap();
        let (code, _, out) = send(&self.r.router, req).await;
        (code, out)
    }
}
