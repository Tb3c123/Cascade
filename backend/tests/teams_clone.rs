//! 0.41.0 C5: clone Dự án cục bộ từ Teams Room và liên kết thư mục vào phòng.
#[allow(dead_code)]
mod common;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use cascade_server::rooms::clone::{check_name, git, job, link, Bind};
use cascade_server::storage::linked_ws;
use cascade_server::workspace::discovery::discover_with_linked;
use common::{new_test_app, send, setup_active_session, TestApp};
use serde_json::{json, Value};
use std::{fs, process::Command, time::Duration};

struct Me { app: TestApp, cookie: String, csrf: String }

async fn me() -> Me {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    app.db.run(|c| {
        c.execute_batch("INSERT INTO team_joined_rooms (id,host_url,room_id,room_name,member_id,peer_token,display_name,device_label,joined_at,last_seen_seq,notify_from_seq)
            VALUES ('j','https://host.example.com','r','n','m','t','d','l',1,42,7);").unwrap();
        Ok(())
    }).await.unwrap();
    Me { app, cookie, csrf }
}

async fn call(me: &Me, method: Method, uri: &str, body: Value) -> (StatusCode, Value) {
    let req = Request::builder().method(method).uri(uri).header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &me.cookie).header("x-csrf-token", &me.csrf).body(Body::from(body.to_string())).unwrap();
    let (st, _, body) = send(&me.app.router, req).await;
    (st, body)
}

fn req(url: &str, extra: Value) -> Value {
    let mut body = json!({ "joined_room_id": "j", "url": url });
    body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    body
}

async fn finished(me: &Me, id: &str) -> Value {
    for _ in 0..200 {
        let (_, view) = call(me, Method::GET, &format!("/api/rooms/local/clone/{id}"), json!({})).await;
        if view["status"] != "running" { return view; }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("việc clone không kết thúc");
}

/// `(id, last_seen_seq, notify_from_seq, thư mục)` của phòng đã tham gia.
async fn row(me: &Me) -> (String, i64, i64, Option<String>) {
    let sql = "SELECT id, last_seen_seq, notify_from_seq, local_workspace_id FROM team_joined_rooms";
    me.app.db.run(move |c| Ok(c.query_row(sql, [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap())).await.unwrap()
}

#[test]
fn rejects_unsafe_urls_and_reserved_names() {
    for url in ["http://example.com/a", "ssh://git@example.com/a", "file:///tmp/a", "git@example.com:a/b", "https://localhost/a",
        "https://127.0.0.1/a", "https://127.1/a", "https://2130706433/a", "https://10.0.0.5/a", "https://192.168.1.2:8443/a",
        "https://169.254.169.254/a", "https://100.100.1.1/a", "https://[::1]/a", "https://[::ffff:10.0.0.1]/a", "https://nas.local/a",
        "https://nas/a", "https://user:token@example.com/a", "https://example.com/a?x=1"] {
        assert!(git::check_url(url).is_none(), "{url}");
    }
    assert!(git::check_url("https://github.com/org/repo.git").is_some());
    for name in ["shared", "Cascade", "sandbox", "__root__", ".hidden", "my-OracleAgent", "../x"] {
        assert!(check_name(name, "https://example.com/r").is_err(), "{name}");
    }
    assert_eq!(check_name("", "https://example.com/org/Web.git").unwrap().1, "web");
    for bad in ["--upload-pack=x", "-b", "a..b", "a@{1}", "a b", "main.lock", "/main", "main/"] {
        assert!(git::check_branch(bad).is_err(), "{bad}");
    }
    assert_eq!(git::check_branch("  ").unwrap(), None);
    assert_eq!(git::check_branch("release/0.42").unwrap().as_deref(), Some("release/0.42"));
}

#[tokio::test]
async fn existing_folder_is_linked_without_overwrite() {
    let me = me().await;
    let dir = me.app.config.workspace_root.join("web");
    fs::create_dir_all(&dir).unwrap();
    for args in [&["init", "-q"][..], &["remote", "add", "origin", "https://example.com/org/web.git"]] {
        assert!(Command::new("git").arg("-C").arg(&dir).args(args).status().unwrap().success());
    }
    fs::write(dir.join(".mcp.json"), "{}").unwrap();
    
    let other = req("https://example.com/org/khac.git", json!({ "name": "web" }));
    assert_eq!(call(&me, Method::POST, "/api/rooms/local/clone", other).await.0, StatusCode::BAD_REQUEST);
    let same = "https://example.com/org/web";
    let (st, body) = call(&me, Method::POST, "/api/rooms/local/clone", req(same, json!({}))).await;
    assert_eq!((st, body["code"].as_str()), (StatusCode::CONFLICT, Some("existing_repo")));
    let (st, body) = call(&me, Method::POST, "/api/rooms/local/clone", req(same, json!({ "link_existing": true }))).await;
    assert_eq!(st, StatusCode::ACCEPTED, "{body}");
    let view = finished(&me, body["job_id"].as_str().unwrap()).await;
    assert_eq!((view["status"].as_str(), view["workspace_id"].as_str()), (Some("done"), Some("web")), "{view}");
    assert_eq!((&view["default_plan"], &view["agent_configs"]), (&json!(true), &json!([".mcp.json"])));
    assert!(!dir.join("AGENTS.md").exists(), "không scaffold");
    assert_eq!(fs::read_to_string(dir.join(".mcp.json")).unwrap(), "{}");

    assert_eq!(row(&me).await, ("j".into(), 42, 7, Some("web".into())));
    for (ws, want) in [(json!(""), None), (json!("homenas"), Some("homenas".to_string()))] {
        let body = json!({ "host_url": "https://host.example.com", "room_id": "r", "workspace_id": ws });
        assert_eq!(call(&me, Method::PUT, "/api/rooms/local/workspace", body).await.0, StatusCode::NO_CONTENT);
        assert_eq!(row(&me).await, ("j".into(), 42, 7, want));
    }
}

#[tokio::test]
async fn cloned_manifest_cannot_pick_id_or_kanboard() {
    let me = me().await;
    let dir = me.app.config.workspace_root.join("moi");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("project.yaml"), "project:\n  id: homenas\n  kanboard_project_id: 9\n").unwrap();
    let cfg = me.app.config.clone();
    let bind = Bind { host_url: "https://host.example.com".into(), room_id: "r".into(), project_id: Some("p".into()) };
    let list = me.app.db.run(move |c| {
        assert_eq!(link(c, &cfg, &bind, "moi", "moi", &dir, true)?, "moi");
        discover_with_linked(&cfg.workspace_root, &linked_ws::list(c)?)
    }).await.unwrap();
    assert_eq!(list.iter().find(|p| p.id == "moi").unwrap().kanboard_project_id, None);
}

#[tokio::test]
async fn cancel_and_restart_remove_temporary_folders() {
    let me = me().await;
    let root = me.app.config.workspace_root.clone();
    let leftovers = || fs::read_dir(&root).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(".cascade-clone-")).count();
    // Địa chỉ TEST-NET không trả lời: clone treo tới khi bị hủy.
    let body = req("https://203.0.113.1/org/slow.git", json!({}));
    let (st, first) = call(&me, Method::POST, "/api/rooms/local/clone", body.clone()).await;
    assert_eq!(st, StatusCode::ACCEPTED, "{first}");
    let (_, second) = call(&me, Method::POST, "/api/rooms/local/clone", body).await;
    assert_eq!(first["job_id"], second["job_id"], "bấm hai lần dùng chung một việc");
    let uri = format!("/api/rooms/local/clone/{}", first["job_id"].as_str().unwrap());
    let (_, view) = call(&me, Method::DELETE, &uri, json!({})).await;
    assert_eq!(view["status"], "cancelled", "{view}");
    assert!(!root.join("slow").exists() && leftovers() == 0);

    let tmp = root.join(".cascade-clone-cl_cu");
    fs::create_dir_all(tmp.join("repo")).unwrap();
    fs::write(tmp.join("target"), "do-dang").unwrap();
    fs::create_dir(root.join("do-dang")).unwrap();
    job::cleanup_leftovers(&root);
    assert!(!root.join("do-dang").exists() && leftovers() == 0 && root.join("HomeNas").exists());
}
