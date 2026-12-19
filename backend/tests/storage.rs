//! Kiểm kê và xoá trên HOME giả trong /tmp; không đụng dữ liệu thật.

use cascade_server::config::AppConfig;
use cascade_server::db::{cli_session_repo, ledger_repo, Db};
use cascade_server::storage::{delete, inventory, preview};
use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const OLD: &str = "11111111-1111-1111-1111-111111111111";
const FRESH: &str = "22222222-2222-2222-2222-222222222222";
const LEAD: &str = "33333333-3333-3333-3333-333333333333";
const AGY: &str = "44444444-4444-4444-4444-444444444444";

fn put(path: &Path, body: &str, age_secs: u64) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
    let when = SystemTime::now() - Duration::from_secs(age_secs);
    File::options().write(true).open(path).unwrap().set_modified(when).unwrap();
}

fn config(root: &Path) -> AppConfig {
    let agy = root.join("agy.sh");
    // Như agy thật: cờ sau mã bị hiểu là mã khác, nên chỉ nhận `conversations clean --yes <mã>`.
    let script = format!("#!/bin/sh\n[ \"$3\" = --yes ] && [ $# -eq 4 ] || exit 1\nrm \"{}/.gemini/antigravity-cli/conversations/$4.db\"\n", root.display());
    fs::write(&agy, script).unwrap();
    fs::set_permissions(&agy, fs::Permissions::from_mode(0o755)).unwrap();
    AppConfig {
        port: 0, db_path: root.join("data/c.db"), data_dir: root.join("data"), workspace_root: root.join("ws"),
        shared_dir: root.join("ws/shared"), claude_home: root.join(".claude"), codex_home: root.join(".codex"),
        agy_bin: agy.to_string_lossy().into_owned(), claude_bin: "none".into(), codex_bin: "none".into(),
        cookie_secure: false, static_dir: None, master_key: [7u8; 32],
    }
}

fn target(cli: &str, id: &str) -> delete::Target {
    delete::Target { cli: cli.into(), native_id: id.into() }
}

#[tokio::test]
async fn inventory_locks_preview_and_delete() {
    let root = PathBuf::from(format!("/tmp/cascade_storage_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("ws/demo")).unwrap();
    fs::write(root.join("ws/demo/project.yaml"), "project:\n  id: demo\n  name: Demo\n").unwrap();
    let cfg = config(&root);
    let proj = root.join(".claude/projects/-x-demo");
    let body = |title: &str| format!(
        "{{\"cwd\":\"{}\",\"customTitle\":\"{title}\"}}\n{{\"message\":{{\"id\":\"m\",\"usage\":{{\"input_tokens\":3,\"output_tokens\":4}}}}}}\n",
        root.join("ws/demo").display());
    put(&proj.join(format!("{OLD}.jsonl")), &body("cũ"), 3600);
    put(&proj.join(format!("{OLD}/sub.txt")), "phụ", 3600);
    put(&proj.join(format!("{FRESH}.jsonl")), &body("mới"), 0);
    put(&proj.join(format!("{LEAD}.jsonl")), &body("[demo] Lead"), 3600);
    put(&proj.join("memory/MEMORY.md"), "giữ", 3600);
    let agy_dir = root.join(".gemini/antigravity-cli");
    put(&agy_dir.join(format!("conversations/{AGY}.db")), "x", 3600);
    put(&agy_dir.join(format!("brain/{AGY}/note.md")), "còn sót sau clean", 3600);
    File::open(agy_dir.join(format!("brain/{AGY}"))).unwrap().set_modified(SystemTime::now() - Duration::from_secs(3600)).unwrap();
    // Thư mục mang tên .jsonl không phải hội thoại.
    put(&proj.join("55555555-5555-5555-5555-555555555555.jsonl/x"), "x", 3600);

    let db = Db::open(&cfg.db_path).unwrap();
    db.run(|c| {
        c.execute("INSERT INTO threads (id,title,created_at,updated_at) VALUES ('t','T',0,0)", []).unwrap();
        cli_session_repo::attach_cli_session(c, "t", "claude", OLD, true, 1)?;
        ledger_repo::record(c, "t", "claude")
    }).await.unwrap();

    let locked = inventory::collect(&db, &cfg).await.unwrap();
    assert_eq!(locked.iter().find(|c| c.cli == "agy").unwrap().lock, Some("unknown"), "không có DB trạng thái thì khoá");
    rusqlite::Connection::open(agy_dir.join("conversation_summaries.db")).unwrap().execute_batch(
        "CREATE TABLE conversation_summaries (conversation_id TEXT, title TEXT, workspace_uris TEXT, status TEXT, not_fully_idle INT)").unwrap();

    // file-history trỏ symlink ra ngoài: phải từ chối, không xoá gì.
    let outside = root.join("outside");
    put(&outside.join(format!("{OLD}/keep")), "giữ", 3600);
    std::os::unix::fs::symlink(&outside, root.join(".claude/file-history")).unwrap();
    let escaped = delete::delete(&db, &cfg, &[target("claude", OLD)], &[], false).await.unwrap();
    assert!(!escaped[0].ok && outside.join(format!("{OLD}/keep")).exists() && proj.join(format!("{OLD}.jsonl")).exists());
    fs::remove_file(root.join(".claude/file-history")).unwrap();

    // Cùng id ở hai dự án: không đoán bản nào.
    let twin = root.join(format!(".claude/projects/-x-twin/{LEAD}.jsonl"));
    put(&twin, "{}", 3600);
    let dup = delete::delete(&db, &cfg, &[target("claude", LEAD)], &[LEAD.into()], false).await.unwrap();
    assert!(!dup[0].ok && twin.exists());
    fs::remove_file(&twin).unwrap();

    let items = inventory::collect(&db, &cfg).await.unwrap();
    let get = |id: &str| items.iter().find(|c| c.native_id == id).unwrap();
    assert_eq!(items.len(), 4);
    assert_eq!((get(OLD).project.as_deref(), get(OLD).tokens, get(OLD).from_cascade), (Some("demo"), Some(7), true));
    assert_eq!((get(FRESH).lock, get(LEAD).lock, get(OLD).lock), (Some("recent"), Some("pinned"), None));

    // Xem trước: chỉ 4 lượt mới nhất, bỏ ngữ cảnh chèn.
    let turns = (0..12).map(|n| format!(
        "{{\"type\":\"USER_INPUT\",\"content\":\"<USER_REQUEST>\\n[Cascade Context]\\n[Yêu cầu hiện tại]\\ncâu {n}\\n</USER_REQUEST>\"}}\n")).collect::<Vec<_>>().concat();
    put(&preview::transcript_path(&cfg, AGY), &(turns + "{\"type\":\"PLANNER_RESPONSE\",\"content\":\"ok\",\"input_tokens\":5,\"output_tokens\":2}\n"), 3600);
    let with_log = inventory::collect(&db, &cfg).await.unwrap();
    let agy_item = with_log.iter().find(|c| c.cli == "agy").unwrap();
    assert_eq!(agy_item.tokens, Some(7));
    let shown = preview::read(&cfg, agy_item);
    assert_eq!(shown.messages.len(), 4);
    assert_eq!((shown.messages[0].text.as_str(), shown.messages[3].role), ("câu 9", "assistant"));
    File::open(agy_dir.join(format!("brain/{AGY}"))).unwrap().set_modified(SystemTime::now() - Duration::from_secs(3600)).unwrap();

    let targets = [target("claude", OLD), target("claude", FRESH), target("claude", LEAD), target("claude", "../../x")];
    let preview = delete::delete(&db, &cfg, &targets, &[], true).await.unwrap();
    assert_eq!(preview.iter().map(|o| o.ok).collect::<Vec<_>>(), [true, false, false, false]);
    assert!(proj.join(format!("{OLD}.jsonl")).exists());

    let done = delete::delete(&db, &cfg, &targets, &[FRESH.into(), LEAD.into()], false).await.unwrap();
    assert_eq!(done.iter().map(|o| o.ok).collect::<Vec<_>>(), [true, false, true, false], "recent không mở khoá được");
    assert!(!proj.join(format!("{OLD}.jsonl")).exists() && !proj.join(OLD).exists());
    assert!(proj.join("memory/MEMORY.md").exists() && proj.join(format!("{FRESH}.jsonl")).exists());
    assert!(db.run(|c| cli_session_repo::list_cli_sessions(c, "t")).await.unwrap().is_empty());

    let agy = delete::delete(&db, &cfg, &[target("agy", AGY)], &[], false).await.unwrap();
    assert!(agy[0].ok, "{:?}", agy[0].error);
    assert!(!agy_dir.join(format!("brain/{AGY}")).exists());
    fs::remove_dir_all(&root).unwrap();
}

#[tokio::test]
async fn interrupted_runs_are_closed_at_startup() {
    let root = PathBuf::from(format!("/tmp/cascade_interrupted_{}", std::process::id()));
    let db = Db::open(&root.join("c.db")).unwrap();
    let (first, second, row) = db.run(|c| {
        c.execute_batch("INSERT INTO threads (id,title,created_at,updated_at) VALUES ('t','T',0,0);
            INSERT INTO messages (id,thread_id,seq,run_id,role,content,status,created_at) VALUES ('m','t',1,'r','assistant','dở dang','streaming',0)").unwrap();
        let first = cli_session_repo::fail_interrupted_runs(c)?;
        let second = cli_session_repo::fail_interrupted_runs(c)?;
        let row: (String, String) = c.query_row("SELECT status, content FROM messages", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        Ok((first, second, row))
    }).await.unwrap();
    assert_eq!((first, second, row.0.as_str()), (1, 0, "failed"));
    assert!(row.1.starts_with("dở dang") && row.1.ends_with("để làm tiếp."));
    fs::remove_dir_all(&root).unwrap();
}
