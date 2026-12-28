//! Bảng worktree: tên nhánh đi kèm thread, chuyển sang chat tiếp nối, xóa thread thì dòng tự mất.

use cascade_server::db::{schema::init_schema, thread_repo::{self, ThreadRow}};
use cascade_server::worktree::store::{self, Worktree};
use rusqlite::Connection;

fn thread(id: &str) -> ThreadRow {
    ThreadRow {
        id: id.into(), title: "x".into(), workspace_id: Some("Demo".into()), workspace_path: None,
        execution_mode: "auto".into(), agent_role: "dev".into(), skills: vec![], preferred_cli: "agy".into(),
        preferred_tier: "balanced".into(), created_at: 0, updated_at: 0, parent_thread_id: None,
        checkpoint_summary: None, preferred_model: String::new(), preferred_effort: String::new(),
        worktree_branch: None, kanboard_task_id: None, kanboard_project_id: None, is_remote_run: false, kind: "personal".into(), archived_at: None, pinned_at: None,
    }
}

#[test]
fn branch_follows_thread_and_rollover() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
    init_schema(&conn).unwrap();
    thread_repo::create_thread(&conn, &thread("t1")).unwrap();
    thread_repo::create_thread(&conn, &thread("t2")).unwrap();
    let w = Worktree { thread_id: "t1".into(), repo_path: "/r".into(), path: "/w".into(), branch: "cascade/x-1".into(), base_ref: "main".into() };
    store::insert(&conn, &w, 1).unwrap();
    let got = thread_repo::get_thread(&conn, "t1").unwrap().unwrap();
    assert_eq!(got.worktree_branch.as_deref(), Some("cascade/x-1"));
    let listed = thread_repo::list_threads(&conn, Default::default(), None, None, 10).unwrap();
    assert_eq!(listed.iter().filter(|t| t.worktree_branch.is_some()).count(), 1);
    assert_eq!(store::by_workspace(&conn, "demo").unwrap().len(), 1, "so khớp không phân biệt hoa thường");

    store::transfer(&conn, "t1", "t2").unwrap();
    assert!(store::get(&conn, "t1").unwrap().is_none());
    assert_eq!(store::get(&conn, "t2").unwrap().unwrap().path, "/w");
    thread_repo::delete_thread(&conn, "t2").unwrap();
    assert!(store::get(&conn, "t2").unwrap().is_none(), "xóa thread thì xóa luôn dòng worktree");
}
