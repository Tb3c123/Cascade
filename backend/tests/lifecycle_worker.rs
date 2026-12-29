//! 0.40: worker dọn phiên — dry-run không đổi gì; xóa thật chỉ chạm phiên đủ điều kiện.
mod common;
use cascade_server::db::{cli_session_repo, lifecycle_repo};
use cascade_server::session::forward::{self, Turn};
use cascade_server::state::AppState;
use cascade_server::storage::lifecycle_worker::run_round;
use common::{new_test_app, TestApp};
use serde_json::json;
use std::{fs, path::PathBuf, time::{Duration, SystemTime}};

fn id(n: u8) -> String { format!("{n}{n}{n}{n}{n}{n}{n}{n}-1111-1111-1111-111111111111") }

/// Phiên `n` gắn thread `t<n>` loại `team_ping`, đã quá hạn; `fresh = false` là phiên cũ (đóng băng).
async fn session(app: &TestApp, n: u8, cwd: &str, fresh: bool) -> PathBuf {
    let file = app.config.claude_home.join(format!("projects/-p/{}.jsonl", id(n)));
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, format!("{}\n", json!({ "cwd": cwd, "customTitle": "việc" }))).unwrap();
    let old = SystemTime::now() - Duration::from_secs(3600);
    fs::File::options().write(true).open(&file).unwrap().set_modified(old).unwrap();
    let thread = format!("t{n}");
    let row = thread.clone();
    app.db.run(move |c| {
        c.execute("INSERT INTO threads (id,title,kind,created_at,updated_at) VALUES (?1,?1,'team_ping',0,0)", [row]).unwrap();
        Ok(())
    }).await.unwrap();
    forward::bind(&app.db, &Turn { thread_id: thread, cli: "claude".into(), seq: 0, fresh, rotated: None }, id(n)).await;
    file
}

/// `(số liên kết, state)` của phiên `n`; `state = None` là không có dòng vòng đời.
async fn db_state(app: &TestApp, n: u8) -> (usize, Option<String>) {
    app.db.run(move |c| {
        let links = cli_session_repo::list_cli_sessions(c, &format!("t{n}"))?.len();
        let row = lifecycle_repo::all(c)?.remove(&("claude".to_string(), id(n)));
        Ok((links, row.map(|r| r.state)))
    }).await.unwrap()
}

/// 1 đủ điều kiện, 2 OracleAgent, 3 phiên cũ, 4 đang chạy, 5 đang ghim.
async fn seed(app: &TestApp) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for (n, cwd, fresh) in [(1, "/x/a", true), (2, "/x/OracleAgent", true), (3, "/x/a", false), (4, "/x/a", true), (5, "/x/a", true)] {
        files.push(session(app, n, cwd, fresh).await);
    }
    app.db.run(|c| {
        c.execute_batch("UPDATE native_session_lifecycle SET last_used_at = 1000;
            UPDATE threads SET pinned_at = 1 WHERE id = 't5';
            INSERT INTO messages (id,thread_id,seq,run_id,role,content,status,created_at)
              VALUES ('m','t4',1,'r','assistant','','streaming',0);").unwrap();
        Ok(())
    }).await.unwrap();
    files
}

fn outcomes(done: &[cascade_server::storage::lifecycle_worker::Handled]) -> Vec<(String, &'static str)> {
    let mut out: Vec<_> = done.iter().map(|h| (h.native_id.clone(), h.outcome)).collect();
    out.sort();
    out
}

#[tokio::test]
async fn dry_run_reports_but_changes_nothing() {
    let app = new_test_app();
    let files = seed(&app).await;
    let st = AppState::new(app.config.clone(), app.db.clone());
    let done = run_round(&st, true).await.unwrap();
    assert_eq!(outcomes(&done), [(id(1), "would_delete"), (id(2), "protected_oracle")]);
    assert!(files.iter().all(|f| f.exists()));
    for n in [1, 2, 4, 5] {
        assert_eq!(db_state(&app, n).await, (1, Some("active".into())), "phiên {n}");
    }
}

#[tokio::test]
async fn real_run_deletes_only_eligible_sessions() {
    let app = new_test_app();
    let files = seed(&app).await;
    let st = AppState::new(app.config.clone(), app.db.clone());
    let ticket = st.rollovers.acquire("t1").unwrap();
    assert_eq!(outcomes(&run_round(&st, false).await.unwrap()), [(id(2), "protected_oracle")], "thread đang khóa");
    assert!(files[0].exists());
    drop(ticket);
    let done = run_round(&st, false).await.unwrap();
    assert_eq!(outcomes(&done), [(id(1), "deleted"), (id(2), "protected_oracle")]);
    assert!(!files[0].exists() && files[1..].iter().all(|f| f.exists()));
    assert_eq!(db_state(&app, 1).await, (0, Some("deleted".into())));
    for n in [2, 4, 5] {
        assert_eq!(db_state(&app, n).await, (1, Some("active".into())), "phiên {n}");
    }
    assert_eq!(db_state(&app, 3).await, (1, None));
    // Sập sau khi xóa tệp: dòng còn `deleting` được hoàn tất ở vòng sau.
    app.db.run(|c| lifecycle_repo::set_state(c, "claude", &id(1), "deleting")).await.unwrap();
    run_round(&st, false).await.unwrap();
    assert_eq!(db_state(&app, 1).await, (0, Some("deleted".into())));
}
