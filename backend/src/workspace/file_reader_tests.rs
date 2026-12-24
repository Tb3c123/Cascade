use super::*;

fn cfg(root: &Path) -> AppConfig {
    AppConfig {
        port: 0,
        db_path: PathBuf::new(),
        data_dir: PathBuf::new(),
        workspace_root: root.to_path_buf(),
        shared_dir: PathBuf::new(),
        claude_home: PathBuf::new(),
        codex_home: PathBuf::new(),
        agy_bin: String::new(),
        claude_bin: String::new(),
        codex_bin: String::new(),
        cookie_secure: false,
        master_key: [0u8; 32],
        static_dir: None,
    }
}

#[test]
fn rejects_path_traversal() {
    let dir = std::env::temp_dir().join("cascade_fr_test_root");
    fs::create_dir_all(&dir).unwrap();
    let err = resolve_safe_path(&cfg(&dir), "../../../../../../etc/passwd", None);
    assert!(err.is_err());
}

#[test]
fn rejects_env_file() {
    let dir = std::env::temp_dir().join("cascade_fr_test_env");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(".env"), "SECRET=1").unwrap();
    let err = resolve_safe_path(&cfg(&dir), ".env", None);
    assert!(err.is_err());
}

#[test]
fn truncates_long_file() {
    let dir = std::env::temp_dir().join("cascade_fr_test_trunc");
    fs::create_dir_all(&dir).unwrap();
    let big = "line\n".repeat(MAX_LINES + 10);
    fs::write(dir.join("big.txt"), big).unwrap();
    let preview = read_file_preview(&cfg(&dir), "big.txt", None).unwrap();
    assert!(preview.truncated);
    assert_eq!(preview.total_lines, MAX_LINES + 10);
}

#[test]
fn html_file_has_html_kind() {
    let dir = std::env::temp_dir().join("cascade_fr_test_html");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("PLAN.html"), "<h1>Plan</h1>").unwrap();
    let preview = read_file_preview(&cfg(&dir), "PLAN.html", None).unwrap();
    assert_eq!(preview.kind, "html");
    assert!(preview.age_secs < 60);
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    fs::File::options().write(true).open(dir.join("PLAN.html")).unwrap().set_modified(old).unwrap();
    assert!(read_file_preview(&cfg(&dir), "PLAN.html", None).unwrap().age_secs >= 7200);
}

#[test]
fn reads_kit_outside_workspace_but_not_credentials() {
    let base = std::env::temp_dir().join("cascade_fr_test_kit");
    let (ws, kit) = (base.join("ws"), base.join("kit"));
    fs::create_dir_all(&ws).unwrap();
    fs::create_dir_all(kit.join("git")).unwrap();
    fs::write(kit.join("A.md"), "# A").unwrap();
    fs::write(kit.join("git/credentials"), "x").unwrap();
    let mut c = cfg(&ws);
    assert!(resolve_safe_path(&c, &kit.join("A.md").to_string_lossy(), None).is_err());
    c.shared_dir = kit.clone();
    assert!(resolve_safe_path(&c, &kit.join("A.md").to_string_lossy(), None).is_ok());
    assert!(resolve_safe_path(&c, &kit.join("git/credentials").to_string_lossy(), None).is_err());
}

#[test]
fn html_allows_up_to_4mb_without_truncation() {
    let dir = std::env::temp_dir().join("cascade_fr_test_html_big");
    fs::create_dir_all(&dir).unwrap();
    let body = format!("<img src=\"data:image/png;base64,{}\">", "A".repeat(400_000));
    fs::write(dir.join("big.html"), &body).unwrap();
    fs::write(dir.join("big.txt"), &body).unwrap();
    assert!(!read_file_preview(&cfg(&dir), "big.html", None).unwrap().truncated);
    assert!(read_file_preview(&cfg(&dir), "big.txt", None).unwrap().truncated);
}
