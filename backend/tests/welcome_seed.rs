//! Lời chào chỉ được tạo một lần, trên bản cài chưa có hội thoại.
use cascade_server::db::{thread_repo, Db};
use cascade_server::welcome::seed;
use std::path::Path;

#[test]
fn welcome_is_created_once() {
    let dir = std::env::temp_dir().join(format!("cascade_welcome_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("c.db");
    Db::open(&path).unwrap();
    let conn = rusqlite::Connection::open(&path).unwrap();
    let root = Path::new("/workspace");
    assert!(!seed(&conn, root, "  ").unwrap());
    assert!(seed(&conn, root, "Chào").unwrap());
    assert!(!seed(&conn, root, "Chào").unwrap());
    let list = thread_repo::list_threads(&conn, Default::default(), None, None, 10).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!((list[0].title.as_str(), list[0].agent_role.as_str()), ("Main", "main"));
}
