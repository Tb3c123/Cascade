//! Tên hội thoại, lúc nào gửi khối ngữ cảnh, lưu mã sớm và bỏ liên kết tới hội thoại agy đã mất.

mod common;

use cascade_server::db::{cli_session_repo, run_repo, thread_repo::ThreadRow};
use cascade_server::orchestrator::handshake::build_turn_prompt;
use cascade_server::runner::{claude, RunSpec};
use cascade_server::session::{gate, header, store, title};
use common::new_test_app;

fn thread(name: &str) -> ThreadRow {
    ThreadRow {
        id: "t".into(), title: name.into(), workspace_id: Some("demo".into()), workspace_path: None,
        execution_mode: "auto".into(), agent_role: "dev".into(), skills: vec![], preferred_cli: "agy".into(),
        preferred_tier: "balanced".into(), created_at: 0, updated_at: 0, parent_thread_id: None,
        checkpoint_summary: None, preferred_model: String::new(), preferred_effort: String::new(),
        worktree_branch: None, kanboard_task_id: None, kanboard_project_id: None, is_remote_run: false, kind: "personal".into(), archived_at: None, pinned_at: None,
    }
}

#[tokio::test]
async fn context_block_is_sent_once_then_only_when_due() {
    let app = new_test_app();
    let t = thread("Sửa lỗi xóa");
    let (first, _) = build_turn_prompt(&t, &app.config, "agy", &[], &[], "Làm đi");
    assert!(first.starts_with("[demo] Sửa lỗi xóa\n\n[Cascade Context]"), "{first}");
    let hash = gate::sent_hash(&first).expect("có khối ngữ cảnh");

    let sessions = app.db.run(move |conn| {
        conn.execute("INSERT INTO threads (id,title,created_at,updated_at) VALUES ('t','T',0,0)", []).unwrap();
        store::bind(conn, "t", "agy", "native-1", 2, 1)?;
        run_repo::upsert_session_progress(conn, "t", "agy", "native-1", 2, 0, 2)?;
        store::mark_context(conn, "t", "agy", &hash)?;
        cli_session_repo::list_cli_sessions(conn, "t")
    }).await.unwrap();
    assert_eq!((sessions[0].turn_count, sessions[0].last_message_seq), (1, Some(2)), "bind không tính là một lượt");

    let (next, _) = build_turn_prompt(&t, &app.config, "agy", &sessions, &[], "Tiếp");
    assert_eq!(next, "Tiếp");
    let (slash, _) = build_turn_prompt(&t, &app.config, "agy", &sessions, &[], "/plan x");
    assert_eq!(slash, "[Yêu cầu hiện tại]\n/plan x");
    let mut old = sessions.clone();
    old[0].turn_count += 10;
    let (again, _) = build_turn_prompt(&t, &app.config, "agy", &old, &[], "Tiếp");
    assert!(again.starts_with(header::START), "{again}");
    let mut moved = t.clone();
    moved.execution_mode = "plan".into();
    let (changed, _) = build_turn_prompt(&moved, &app.config, "agy", &sessions, &[], "Tiếp");
    assert!(changed.contains("Mode: plan"));
}

#[test]
fn claude_gets_the_block_as_system_prompt() {
    let app = new_test_app();
    let (prompt, _) = build_turn_prompt(&thread("T"), &app.config, "claude", &[], &[], "Chào");
    let spec = RunSpec {
        thread_id: "t".into(), workspace_id: Some("demo".into()), cli: "claude".into(), model: String::new(),
        effort: String::new(), execution_mode: "auto".into(), cwd: "/tmp".into(), attach_shared_dir: false,
        native_session_id: None, thread_title: "T".into(), prompt, ephemeral: false, bwrap_ready: false,
        dispatch_depth: 0, internal_token: String::new(), run_id: String::new(), message_id: String::new(), strict_read_only: false,
    };
    let args = claude::build_args(&app.config, &spec);
    assert_eq!(args[1], "[Yêu cầu hiện tại]\nChào");
    let at = args.iter().position(|a| a == "--append-system-prompt").unwrap();
    assert!(args[at + 1].starts_with(header::START) && args[at + 1].ends_with(header::END));
}

#[tokio::test]
async fn lost_agy_conversation_is_unlinked_only_when_directory_is_readable() {
    let app = new_test_app();
    let mut sessions = app.db.run(|conn| {
        conn.execute("INSERT INTO threads (id,title,created_at,updated_at) VALUES ('t','T',0,0)", []).unwrap();
        store::bind(conn, "t", "agy", "gone", 1, 1)?;
        cli_session_repo::list_cli_sessions(conn, "t")
    }).await.unwrap();
    let dir = cascade_server::storage::agy_home(&app.config).join("conversations");
    if !dir.exists() {
        assert!(!store::drop_lost(&app.db, &app.config, "agy", &mut sessions).await);
    }
    std::fs::create_dir_all(&dir).unwrap();
    assert!(store::drop_lost(&app.db, &app.config, "agy", &mut sessions).await);
    assert!(sessions.is_empty());
    let left = app.db.run(|conn| cli_session_repo::list_cli_sessions(conn, "t")).await.unwrap();
    assert!(left.is_empty());
}

#[test]
fn titles_are_prefixed_once_and_continuations_keep_the_name() {
    assert_eq!(title::line(&thread("[Demo] Lead"), "x"), "[Demo] Lead");
    assert_eq!(title::line(&thread("Hội thoại mới"), "sửa\nlỗi"), "[demo] sửa lỗi");
    for old in [" X ", "X (phần 2)", "X (Tiếp nối)", "X (Tiếp nối) (phần 3)"] {
        assert_eq!(title::next_part(old), "X");
    }
    assert_eq!(title::next_part("X (phần cuối)"), "X (phần cuối)");
}
