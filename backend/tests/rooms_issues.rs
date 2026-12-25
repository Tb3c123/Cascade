//! Issue Workspace: mã Issue, bình luận, Agent, Inbox, báo cáo, thu hồi Member, tương thích 0.24.x.
#[allow(dead_code)]
mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::db::rooms::work::artifacts::{self, NewArtifact};
use cascade_server::db::Db;
use common::{new_test_app, send, setup_active_session};
use serde_json::{json, Value};

type Auth = Vec<(&'static str, String)>;

async fn call(app: &Router, method: &str, url: &str, auth: &Auth, body: Value) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(url).header(header::CONTENT_TYPE, "application/json");
    for (k, v) in auth {
        b = b.header(*k, v);
    }
    let (st, _, out) = send(app, b.body(Body::from(body.to_string())).unwrap()).await;
    (st, out)
}

#[tokio::test]
async fn issue_workspace_flow() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let host: Auth = vec![("cookie", cookie.clone()), ("x-csrf-token", csrf)];
    let r = &app.router;

    let (_, snap) = call(r, "POST", "/api/rooms", &host, json!({ "name": "Wedding" })).await;
    assert_eq!(snap["protocol_version"], 2);
    let room = snap["room"]["id"].as_str().unwrap().to_string();
    let base = format!("/api/rooms/{room}");
    let who = json!({ "invite_code": snap["room"]["invite_code"], "display_name": "Minh", "device_label": "Mac" });
    let (_, joined) = call(r, "POST", &format!("{base}/join"), &vec![], who).await;
    let member: Auth = vec![("authorization", format!("Bearer {}", joined["peer_token"].as_str().unwrap()))];

    let issues = format!("{base}/issues");
    let (st, one) = call(r, "POST", &issues, &member, json!({ "title": "Form RSVP", "priority": "high" })).await;
    assert_eq!((st, one["code"].as_str(), one["status"].as_str()), (StatusCode::CREATED, Some("WED-1"), Some("todo")), "{one}");
    let (_, two) = call(r, "POST", &issues, &host, json!({ "title": "SEO", "status": "backlog" })).await;
    assert_eq!(two["code"], "WED-2");
    assert_eq!(call(r, "POST", &issues, &member, json!({ "title": "x", "status": "xong" })).await.0, StatusCode::BAD_REQUEST);
    let iid = one["id"].as_str().unwrap();

    let comments = format!("{issues}/{iid}/comments");
    let (st, c) = call(r, "POST", &comments, &member, json!({ "body": "Đang xem" })).await;
    assert_eq!((st, c["kind"].as_str(), c["issue_id"].as_str()), (StatusCode::CREATED, Some("comment"), Some(iid)));
    assert_eq!(call(r, "GET", &comments, &host, json!({})).await.1["comments"][0]["body"], "Đang xem");

    let agents = format!("{base}/agents");
    let new = json!({ "name": "Marcus", "cli": "claude", "instructions": "bí mật của Host" });
    let (st, agent) = call(r, "POST", &agents, &host, new).await;
    assert_eq!((st, agent["local"]["cli"].as_str()), (StatusCode::CREATED, Some("claude")), "{agent}");
    let seen = call(r, "GET", &agents, &member, json!({})).await.1;
    assert!(seen["agents"][0].get("local").is_none() && !seen.to_string().contains("bí mật"), "{seen}");
    let one_agent = format!("{agents}/{}", agent["id"].as_str().unwrap());
    assert_eq!(call(r, "PATCH", &one_agent, &member, json!({ "name": "x" })).await.0, StatusCode::FORBIDDEN);
    let run = format!("{issues}/{iid}/runs");
    assert_eq!(call(r, "POST", &run, &member, json!({})).await.0, StatusCode::FORBIDDEN);
    assert_eq!(call(r, "DELETE", &one_agent, &host, json!({})).await.0, StatusCode::NO_CONTENT);
    assert!(call(r, "GET", &agents, &host, json!({})).await.1["agents"].as_array().unwrap().is_empty());

    let inbox = format!("{base}/inbox");
    assert!(call(r, "GET", &inbox, &host, json!({})).await.1["items"].as_array().unwrap().is_empty());
    let (_, moved) = call(r, "PATCH", &format!("{issues}/{iid}"), &member, json!({ "status": "in_review" })).await;
    assert_eq!(moved["status"], "in_review");
    let items = call(r, "GET", &inbox, &host, json!({})).await.1;
    assert_eq!((items["items"][0]["kind"].as_str(), items["items"][0]["issue_code"].as_str()), (Some("in_review"), Some("WED-1")));

    let rid = room.clone();
    app.db.run(move |c| artifacts::insert(c, &NewArtifact {
        id: "art_1", room_id: &rid, issue_id: "", run_id: "", title: "t", html: "<h1>Báo cáo</h1>",
    }, 1)).await.unwrap();
    let req = Request::get(format!("{base}/artifacts/art_1")).header(header::COOKIE, &cookie).body(Body::empty()).unwrap();
    let (st, hdr, _) = send(r, req).await;
    assert_eq!(st, StatusCode::OK);
    assert!(hdr[header::CONTENT_SECURITY_POLICY].to_str().unwrap().contains("sandbox allow-scripts"));
    assert!(hdr[header::CONTENT_TYPE].to_str().unwrap().starts_with("text/html"));

    let snap_url = format!("{base}/snapshot");
    let full = call(r, "GET", &snap_url, &host, json!({})).await.1;
    assert!(full["messages"].as_array().unwrap().is_empty(), "bình luận không lẫn vào kênh");
    assert_eq!((full["tasks"][0]["status"].as_str(), full["tasks"].as_array().unwrap().len()), (Some("doing"), 2));
    // Sửa tiêu đề bằng API cũ không được làm mất trạng thái `in_review`.
    call(r, "PATCH", &format!("{base}/tasks/{iid}"), &member, json!({ "title": "Form mới", "status": "doing" })).await;
    let now = call(r, "GET", &issues, &host, json!({})).await.1;
    assert_eq!((now["issues"][0]["title"].as_str(), now["issues"][0]["status"].as_str()), (Some("Form mới"), Some("in_review")));

    let kick = format!("{base}/members/{}", joined["member_id"].as_str().unwrap());
    assert_eq!(call(r, "DELETE", &kick, &member, json!({})).await.0, StatusCode::FORBIDDEN);
    assert_eq!(call(r, "DELETE", &kick, &host, json!({})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(call(r, "GET", &snap_url, &member, json!({})).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(call(r, "GET", &snap_url, &host, json!({})).await.1["members"].as_array().unwrap().len(), 1);

    // Di trú: việc cũ trong `team_tasks` được chép đúng một lần, đánh số nối tiếp.
    let rid = room.clone();
    app.db.run(move |c| {
        c.execute("INSERT INTO team_tasks (id, room_id, title, status, created_at, updated_at) VALUES ('tk_old', ?1, 'Cũ', 'doing', 1, 1)", [rid]).unwrap();
        Ok(())
    }).await.unwrap();
    for _ in 0..2 {
        Db::open(&app.config.db_path).unwrap();
    }
    let after = call(r, "GET", &issues, &host, json!({})).await.1["issues"].clone();
    assert_eq!(after.as_array().unwrap().len(), 3);
    assert_eq!((after[2]["code"].as_str(), after[2]["status"].as_str()), (Some("WED-3"), Some("in_progress")));
}
