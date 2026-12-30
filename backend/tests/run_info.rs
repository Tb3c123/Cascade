//! Đồng hồ của lượt chạy: `run_info`, `server_now`, sự kiện `run_snapshot` và mốc giờ trên thẻ worker.
mod common;
mod delegate_rig;
use axum::body::Body;
use axum::http::{header, Request};
use cascade_server::auth::unix_now;
use cascade_server::runner::process::StreamSignal;
use common::{send, setup_active_session};
use delegate_rig::{rig, Rig};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

async fn get(r: &Rig, cookie: &str, uri: &str) -> Value {
    send(&r.router, Request::get(uri).header(header::COOKIE, cookie).body(Body::empty()).unwrap()).await.2
}

/// Khung SSE đầu tiên: `(tên sự kiện, dữ liệu, có id)`. Luồng còn mở nên không đọc tới hết.
async fn first_event(r: &Rig, cookie: &str) -> (String, Value, bool) {
    let req = Request::get("/api/threads/goc/stream?run_id=r").header(header::COOKIE, cookie).body(Body::empty()).unwrap();
    let mut body = r.router.clone().oneshot(req).await.unwrap().into_body();
    let raw = String::from_utf8(body.frame().await.unwrap().unwrap().into_data().unwrap().to_vec()).unwrap();
    let field = |k: &str| raw.lines().find_map(|l| l.strip_prefix(k)).map(|v| v.trim().to_string());
    (field("event:").unwrap(), serde_json::from_str(&field("data:").unwrap()).unwrap(), field("id:").is_some())
}

#[tokio::test]
async fn threads_and_snapshot_expose_the_lead_and_worker_clocks() {
    let r = rig().await;
    let (cookie, _, _) = setup_active_session(&r.router).await;
    let lead = r.st.runs.get("r").unwrap();
    lead.observe(&StreamSignal::Tool { tool_id: "1".into(), name: "Bash".into(), phase: "started".into(), summary: String::new() });
    let list = get(&r, &cookie, "/api/threads").await;
    let now = unix_now();
    assert!((now - list["server_now"].as_i64().unwrap()).abs() <= 2, "giây, không phải mili giây: {list}");
    let of = |id: &str| list["items"].as_array().unwrap().iter().find(|t| t["id"] == id).unwrap()["run_info"].clone();
    assert!(of("dich").is_null(), "thread không chạy thì không có đồng hồ");
    let info = of("goc");
    assert_eq!((&info["run_id"], &info["step"], &info["waiting_workers"]), (&json!("r"), &json!("Bash"), &json!(false)));
    for key in ["started_at", "step_started_at", "last_event_at"] { assert!((now - info[key].as_i64().unwrap()).abs() <= 5, "{key}"); }

    // Hai worker chiếm hết chỗ của claude, worker thứ ba phải xếp hàng.
    let read_only = json!({ "scope": [] });
    let (a, wa) = r.start(read_only.clone()).await;
    let (b, _) = r.start(read_only.clone()).await;
    r.until_spawned(2).await;
    let (c, wc) = r.start(read_only).await;
    let one = get(&r, &cookie, "/api/threads/goc").await;
    assert!(one["server_now"].is_i64() && one["thread"]["run_info"]["waiting_workers"] == true, "{one}");

    let (event, snap, has_id) = first_event(&r, &cookie).await;
    assert_eq!((event.as_str(), has_id), ("run_snapshot", false));
    assert!(snap["server_now"].is_i64() && snap["run_info"]["step"] == "Bash", "{snap}");
    let card = |id: &str| snap["workers"].as_array().unwrap().iter().find(|w| w["worker_id"] == id).unwrap().clone();
    let (running, queued) = (card(&wa), card(&wc));
    assert!(running["queued"] == false && running["started_at"].is_i64() && running["status"] == "running", "{running}");
    assert!(queued["queued"] == true && queued["started_at"].is_null(), "{queued}");
    for key in ["step", "step_started_at", "last_event_at"] { assert!(running.get(key).is_some(), "thiếu {key}"); }

    r.open_gate();
    r.wait(&[&a, &b, &c]).await;
    let done = r.card(&wa);
    assert_eq!((&done["status"], &done["queued"], &done["step"]), (&json!("done"), &json!(false), &Value::Null));
    assert!(done["ended_at"].as_i64().unwrap() >= done["started_at"].as_i64().unwrap(), "{done}");
    lead.mark_finished();
    let (event, snap, _) = first_event(&r, &cookie).await;
    assert_eq!((event.as_str(), &snap["run_info"], &snap["workers"]), ("run_snapshot", &Value::Null, &json!([])));
}
