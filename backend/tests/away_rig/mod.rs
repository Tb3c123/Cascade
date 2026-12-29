//! Phòng có Host đi vắng, dự án là kho git và `claude` giả.
use crate::common::{new_test_app, send, setup_active_session, TestApp};
use axum::{body::Body, http::{header, Request, StatusCode}, Router};
use cascade_server::api::build_router;
use cascade_server::state::AppState;
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

pub type Auth = Vec<(&'static str, String)>;

pub async fn call(app: &Router, method: &str, url: &str, auth: &Auth, body: Value) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(url).header(header::CONTENT_TYPE, "application/json");
    for (k, v) in auth { b = b.header(*k, v); }
    let (st, _, out) = send(app, b.body(Body::from(body.to_string())).unwrap()).await;
    (st, out)
}

pub struct Rig { pub app: TestApp, pub r: Router, pub host: Auth, pub peer: Auth, pub base: String, pub dump: PathBuf, host_member: Value }

impl Rig {
    pub async fn ping(&self, body: &str) -> String {
        let msg = json!({ "body": body, "target_member_id": self.host_member, "target_kind": "ai" });
        let (status, out) = call(&self.r, "POST", &format!("{}/messages", self.base), &self.peer, msg).await;
        assert_eq!(status, StatusCode::CREATED, "{out}");
        out["id"].as_str().unwrap().to_string()
    }

    pub async fn messages(&self) -> Value {
        call(&self.r, "GET", &format!("{}/messages", self.base), &self.peer, json!({})).await.1["messages"].clone()
    }
}

pub async fn wait(m: &Rig, id: &str, done: impl Fn(&Value) -> bool) -> Value {
    let mut last = Value::Null;
    for _ in 0..200 {
        last = m.messages().await.as_array().unwrap().iter().find(|x| x["id"] == id).unwrap().clone();
        if done(&last) { return last; }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("quá thời gian chờ: {last}");
}

fn git(dir: &std::path::Path, args: &[&str]) {
    let ok = std::process::Command::new("git").arg("-C").arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args).output().unwrap();
    assert!(ok.status.success(), "{args:?}: {}", String::from_utf8_lossy(&ok.stderr));
}

pub async fn rig() -> Rig {
    let app = new_test_app();
    let repo = app.config.workspace_root.join("Cascade");
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "init"]);
    let (bin, dump) = (app.root.join("claude-bin"), app.root.join("dump"));
    let script = format!("#!/bin/sh\n[ \"$1\" = auth ] && exit 0\necho \"$@\" >> {}\ncase \"$2\" in *GHI-TEP*) echo x > moi.txt;; esac\n\
        echo '{{\"type\":\"stream_event\",\"event\":{{\"delta\":{{\"text\":\"BI-MAT-KE-HOACH\"}}}}}}'\necho '{{\"type\":\"result\"}}'\n", dump.display());
    std::fs::write(&bin, script).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut cfg = app.config.clone();
    cfg.claude_bin = bin.to_string_lossy().into_owned();
    let r = build_router(AppState::new(cfg, app.db.clone()));
    let (cookie, csrf, _) = setup_active_session(&r).await;
    let host: Auth = vec![("cookie", cookie), ("x-csrf-token", csrf)];
    let (_, snap) = call(&r, "POST", "/api/rooms", &host, json!({ "name": "Wedding", "workspace_id": "cascade" })).await;
    let base = format!("/api/rooms/{}", snap["room"]["id"].as_str().unwrap());
    let host_member = snap["members"][0]["id"].clone();
    let who = json!({ "invite_code": snap["room"]["invite_code"], "display_name": "Minh", "device_label": "Mac" });
    let (_, joined) = call(&r, "POST", &format!("{base}/join"), &vec![], who).await;
    let peer: Auth = vec![("authorization", format!("Bearer {}", joined["peer_token"].as_str().unwrap()))];
    let away = json!({ "presence": "away", "away_plan": true });
    assert_eq!(call(&r, "PUT", "/api/rooms/local/ai-policy", &host, away).await.0, StatusCode::OK);
    Rig { app, r, host, peer, base, dump, host_member }
}
