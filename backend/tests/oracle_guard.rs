//! Guard OracleAgent: 3 CLI × nơi lộ dấu vết × đường xóa; dữ liệu trên đĩa và trong DB giữ nguyên.
mod common;
use axum::{body::Body, http::{header, Request, StatusCode}};
use cascade_server::db::{cli_session_repo::{self, CliSessionRow}, ledger_repo};
use cascade_server::storage::{delete, native_cleanup};
use common::{new_test_app, send, setup_active_session, TestApp};
use serde_json::json;
use std::{fs, os::unix::fs::symlink, path::{Path, PathBuf}, time::{Duration, SystemTime}};

fn put(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
    let old = SystemTime::now() - Duration::from_secs(3600);
    fs::File::options().write(true).open(path).unwrap().set_modified(old).unwrap();
}

fn agy_home(app: &TestApp) -> PathBuf { app.root.join(".gemini/antigravity-cli") }

/// Tạo phiên gốc với tiêu đề, cwd và (tùy chọn) thư mục thứ hai; trả tệp chính.
fn native(app: &TestApp, cli: &str, id: &str, title: &str, cwd: &str, extra: &str) -> PathBuf {
    let (file, body) = match cli {
        "claude" => (app.config.claude_home.join(format!("projects/-p/{id}.jsonl")),
            format!("{}\n{}\n", json!({"cwd": cwd, "customTitle": title}), json!({"cwd": extra}))),
        "codex" => (app.config.codex_home.join(format!("sessions/2026/r-{id}.jsonl")), format!("{}\n{}\n{}\n",
            json!({"type":"session_meta","payload":{"id": id,"cwd": cwd}}),
            json!({"type":"turn_context","payload":{"cwd": extra}}),
            json!({"type":"event_msg","payload":{"type":"user_message","message": title}}))),
        _ => {
            let db = rusqlite::Connection::open(agy_home(app).join("conversation_summaries.db")).unwrap();
            let uris = json!([format!("file://{cwd}"), format!("file://{extra}")]).to_string();
            db.execute("INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, 'idle', 0)", [id, title, &uris]).unwrap();
            (agy_home(app).join(format!("conversations/{id}.db")), "x".into())
        }
    };
    put(&file, &body);
    file
}

fn app() -> TestApp {
    let app = new_test_app();
    fs::create_dir_all(agy_home(&app).join("conversations")).unwrap();
    rusqlite::Connection::open(agy_home(&app).join("conversation_summaries.db")).unwrap().execute_batch(
        "CREATE TABLE conversation_summaries (conversation_id TEXT, title TEXT, workspace_uris TEXT, status TEXT, not_fully_idle INT)").unwrap();
    app
}

/// Project liên kết `w<n>` và thread `t<n>` gắn một phiên.
async fn thread(app: &TestApp, n: usize, dir: &Path, cli: &str, id: &str, message: &str) {
    let (dir, cli, id, msg) = (dir.to_string_lossy().into_owned(), cli.to_string(), id.to_string(), message.to_string());
    app.db.run(move |c| {
        c.execute("INSERT INTO linked_workspaces (id,name,dir,created_at) VALUES (?1, ?1, ?2, 0)", [format!("w{n}"), dir]).unwrap();
        c.execute("INSERT INTO threads (id,title,workspace_id,created_at,updated_at) VALUES (?1,'T',?2,0,0)",
            [format!("t{n}"), format!("w{n}")]).unwrap();
        c.execute("INSERT INTO messages (id,thread_id,seq,run_id,role,content,status,created_at) VALUES (?1,?2,1,'r','user',?3,'complete',0)",
            [format!("m{n}"), format!("t{n}"), msg]).unwrap();
        cli_session_repo::attach_cli_session(c, &format!("t{n}"), &cli, &id, true, 1)?;
        ledger_repo::record(c, &format!("t{n}"), &cli)
    }).await.unwrap();
}

async fn counts(app: &TestApp) -> [i64; 4] {
    app.db.run(|c| Ok(["threads", "thread_cli_sessions", "native_session_ledger", "linked_workspaces"]
        .map(|t| c.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0)).unwrap()))).await.unwrap()
}

async fn http_delete(app: &TestApp, auth: &(String, String, Vec<u8>), uri: String) -> (StatusCode, String) {
    let req = Request::delete(uri).header(header::COOKIE, &auth.0).header("x-csrf-token", &auth.1).body(Body::empty()).unwrap();
    let (st, _, body) = send(&app.router, req).await;
    (st, body.to_string())
}

#[tokio::test]
async fn oracle_data_survives_every_delete_path() {
    let app = app();
    let auth = setup_active_session(&app.router).await;
    let mut cases = Vec::new();
    for cli in ["agy", "claude", "codex"] {
        for kind in ["cwd", "uri", "title", "linked", "symlink", "case", "message"] {
            let n = cases.len() + 1;
            let base = app.root.join(format!("c{n}"));
            let (clean, secret) = (base.join("clean"), base.join("OracleAgent"));
            fs::create_dir_all(&clean).unwrap();
            fs::create_dir_all(&secret).unwrap();
            symlink(&secret, base.join("innocent")).unwrap();
            let s = |p: PathBuf| p.to_string_lossy().into_owned();
            let (mut title, mut cwd, mut extra, mut ws) = ("việc".to_string(), s(clean.clone()), s(clean.clone()), clean);
            match kind {
                "cwd" => cwd = s(secret),
                "uri" => extra = s(secret).replace("OracleAgent", if cli == "agy" { "%4FracleAgent" } else { "OracleAgent" }),
                "title" => title = "[x] oracleagent".into(),
                "linked" => ws = base.join("innocent"),
                "symlink" => cwd = s(base.join("innocent")),
                "case" => cwd = s(base.join("gone/ORACLEAGENT")),
                _ => {}
            }
            let id = format!("{n:08}-1111-1111-1111-111111111111");
            let file = native(&app, cli, &id, &title, &cwd, &extra);
            thread(&app, n, &ws, cli, &id, if kind == "message" { "dọn OracleAgent" } else { "chào" }).await;
            cases.push((cli, kind, n, id, file));
        }
    }
    let before = counts(&app).await;
    for (cli, kind, n, id, file) in &cases {
        let target = delete::Target { cli: cli.to_string(), native_id: id.clone() };
        let err = delete::delete(&app.db, &app.config, &[target], &[id.clone()], false).await.err()
            .unwrap_or_else(|| panic!("{cli}/{kind}: xóa phiên không bị chặn"));
        assert!(err.status() == StatusCode::CONFLICT && err.to_string().contains("thuộc OracleAgent"), "{cli}/{kind}: {err}");
        for uri in [format!("/api/threads/t{n}"), format!("/api/workspaces/w{n}?delete_files=true")] {
            let (st, body) = http_delete(&app, &auth, uri.clone()).await;
            assert!(st == StatusCode::CONFLICT && body.contains("thuộc OracleAgent"), "{cli}/{kind} {uri}: {st} {body}");
        }
        assert!(file.exists(), "{cli}/{kind}: mất tệp");
    }
    assert_eq!(counts(&app).await, before);
}

#[tokio::test]
async fn worktree_cleanup_errors_and_normal_delete() {
    let app = app();
    let auth = setup_active_session(&app.router).await;
    let secret = app.root.join("OracleAgent");
    let clean = app.root.join("clean");
    fs::create_dir_all(&secret).unwrap();
    fs::create_dir_all(&clean).unwrap();
    symlink(&secret, app.root.join("innocent")).unwrap();
    for (dir, branch) in [(secret.clone(), "a"), (app.root.join("innocent"), "a"), (clean.clone(), "cascade/ORACLE")] {
        let err = cascade_server::worktree::ops::remove(&app.root, &dir, branch, true).unwrap_err();
        assert!(err.starts_with("protected_oracle") && dir.exists(), "{err}");
    }
    let id = "99999999-1111-1111-1111-111111111111";
    let file = native(&app, "claude", id, "việc", &clean.to_string_lossy(), "");
    thread(&app, 1, &clean, "claude", id, "chào").await;
    // Kiểm kê hỏng (thư mục gốc đọc lỗi): không xóa, không mất sổ, không báo "deleted".
    let projects = app.config.claude_home.join("projects");
    fs::rename(&projects, app.root.join("moved")).unwrap();
    fs::write(&projects, "không phải thư mục").unwrap();
    let rows = vec![CliSessionRow { thread_id: "t1".into(), cli: "claude".into(), native_id: id.into(), created_by_app: true,
        last_message_seq: None, turn_count: 0, est_bytes: 0, updated_at: 0, ctx_tokens: None, ctx_hash: None, ctx_turn: 0 }];
    let report = native_cleanup::cleanup_thread_sessions(&app.db, &app.config, &rows, false).await;
    assert!(report.deleted.is_empty() && report.failed.len() == 1);
    assert_eq!(counts(&app).await, [1, 1, 1, 1]);
    assert_eq!(http_delete(&app, &auth, "/api/threads/t1".into()).await.0, StatusCode::CONFLICT, "không xác minh được");
    fs::remove_file(&projects).unwrap();
    fs::rename(app.root.join("moved"), &projects).unwrap();
    // Phiên bình thường vẫn xóa được.
    let (st, body) = http_delete(&app, &auth, "/api/threads/t1".into()).await;
    assert!(st == StatusCode::OK && !file.exists(), "{st} {body}");
    assert_eq!(http_delete(&app, &auth, "/api/workspaces/w1".into()).await.0, StatusCode::OK);
    assert_eq!(counts(&app).await, [0, 0, 0, 0]);
}
