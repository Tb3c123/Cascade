//! Lượt Agent thật trên Host (CLI `claude` giả): sang `in_review`, lưu báo cáo, và Dừng.
#[allow(dead_code)]
mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::api::build_router;
use cascade_server::state::AppState;
use common::{new_test_app, send, setup_active_session};
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

struct Api { router: Router, cookie: String, csrf: String }

impl Api {
    async fn call(&self, method: &str, url: &str, body: Value) -> (StatusCode, Value) {
        let req = Request::builder().method(method).uri(url).header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &self.cookie).header("x-csrf-token", &self.csrf)
            .body(Body::from(body.to_string())).unwrap();
        let (st, _, out) = send(&self.router, req).await;
        (st, out)
    }
    async fn settled(&self, base: &str, run: &str) -> Value {
        for _ in 0..200 {
            let all = self.call("GET", &format!("{base}/issues"), json!({})).await.1;
            let found = all["runs"].as_array().unwrap().iter().find(|r| r["id"] == run).cloned().unwrap();
            if found["status"] != "running" {
                // Issue được cập nhật trong cùng một lượt ghi với Run.
                return json!({ "run": found, "issue": all["issues"][0] });
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("lượt chạy không kết thúc");
    }
}

#[tokio::test]
async fn run_reaches_review_with_artifact_and_can_be_stopped() {
    let app = new_test_app();
    let slow = app.root.join("slow");
    let bin = app.root.join("claude-bin");
    let script = format!(
        "#!/bin/sh\n[ \"$1\" = auth ] && exit 0\n[ -f {} ] && sleep 30\nmkdir -p .ai\n\
         echo '<h1>Xong /mnt/x/bi-mat.txt</h1>' > .ai/REPORT-WED-1.html\n\
         echo '{{\"type\":\"stream_event\",\"event\":{{\"delta\":{{\"text\":\"Xong, xem .ai/REPORT-WED-1.html\"}}}}}}'\n\
         echo '{{\"type\":\"result\"}}'\n",
        slow.display()
    );
    std::fs::write(&bin, script).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut cfg = app.config.clone();
    cfg.claude_bin = bin.to_string_lossy().into_owned();
    let router = build_router(AppState::new(cfg, app.db.clone()));
    let (cookie, csrf, _) = setup_active_session(&router).await;
    let api = Api { router, cookie, csrf };

    let (_, snap) = api.call("POST", "/api/rooms", json!({ "name": "Wedding" })).await;
    let base = format!("/api/rooms/{}", snap["room"]["id"].as_str().unwrap());
    let (_, agent) = api.call("POST", &format!("{base}/agents"), json!({ "name": "Marcus", "cli": "claude" })).await;
    let (_, issue) = api.call("POST", &format!("{base}/issues"), json!({ "title": "Đổi màu" })).await;
    let runs = format!("{base}/issues/{}/runs", issue["id"].as_str().unwrap());

    let (st, run) = api.call("POST", &runs, json!({ "agent_id": agent["id"] })).await;
    assert_eq!(st, StatusCode::CREATED, "{run}");
    assert!(run["thread_id"].as_str().unwrap().starts_with("thr_"));
    let done = api.settled(&base, run["id"].as_str().unwrap()).await;
    assert_eq!(done["run"]["status"], "completed", "{done}");
    assert_eq!(done["issue"]["status"], "in_review");
    assert!(done["run"]["summary"].as_str().unwrap().starts_with("Xong"));
    let url = done["issue"]["report_url"].as_str().unwrap();
    assert!(url.ends_with(done["run"]["artifact_id"].as_str().unwrap()) && url.contains("/artifacts/art_"), "{done}");
    let req = Request::get(url).header(header::COOKIE, &api.cookie).body(Body::empty()).unwrap();
    let resp = tower::ServiceExt::oneshot(api.router.clone(), req).await.unwrap();
    let body = http_body_util::BodyExt::collect(resp.into_body()).await.unwrap().to_bytes();
    let html = String::from_utf8_lossy(&body);
    assert!(html.contains("[shared]/bi-mat.txt") && !html.contains("/mnt/x"), "{html}");

    std::fs::write(&slow, "").unwrap();
    let (st, run) = api.call("POST", &runs, json!({})).await;
    assert_eq!(st, StatusCode::CREATED, "{run}");
    assert_eq!(api.call("POST", &runs, json!({})).await.0, StatusCode::CONFLICT);
    let id = run["id"].as_str().unwrap();
    let (st, asked) = api.call("POST", &format!("{base}/runs/{id}/cancel"), json!({})).await;
    assert_eq!((st, &asked["cancel_requested"]), (StatusCode::OK, &json!(true)));
    let stopped = api.settled(&base, id).await;
    assert_eq!((&stopped["run"]["status"], &stopped["issue"]["status"]), (&json!("cancelled"), &json!("todo")), "{stopped}");
}
