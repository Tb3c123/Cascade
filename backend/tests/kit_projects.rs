//! Đồng bộ luật dự án: Cascade gọi tool của kit, đọc JSON trả về, báo lỗi rõ ràng.
//! Image test không có python nên tool giả viết bằng sh, chạy qua `CASCADE_PYTHON=sh`.

use cascade_server::config::AppConfig;
use cascade_server::error::AppError;
use cascade_server::kit::projects::{self, parse_report, BRIDGE};
use std::fs;
use std::path::{Path, PathBuf};

fn config(root: &Path, shared: PathBuf) -> AppConfig {
    AppConfig {
        port: 0, db_path: root.join("c.db"), data_dir: root.join("data"), workspace_root: root.join("ws"),
        shared_dir: shared, claude_home: root.join(".claude"), codex_home: root.join(".codex"),
        agy_bin: "none".into(), claude_bin: "none".into(), codex_bin: "none".into(),
        cookie_secure: false, static_dir: None, master_key: [7u8; 32],
    }
}

fn kit_with(root: &Path, name: &str, script: &str) -> PathBuf {
    let kit = root.join(name);
    let path = kit.join(BRIDGE);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, script).unwrap();
    kit
}

/// $1=--sync-all $2=<root> $3=--check (nếu chỉ xem). Ghi thật thì để lại tệp `synced`.
const FAKE: &str = r#"
echo "pyc=$PYTHONDONTWRITEBYTECODE" > "$2/env"
if [ "$3" = "--check" ]; then
  echo "[OK] dòng in lẫn"
  printf '[{"project_dir":"%s/cascade/app","changed":[]},{"project_dir":"%s/Beta","changed":[".claude/settings.json"]}]\n' "$2" "$2"
else
  touch "$2/synced"
  printf '[{"project_dir":"%s/Beta","changed":[".claude/settings.json"]}]\n' "$2"
fi
"#;

#[tokio::test]
async fn kit_tool_reports_and_syncs_project_rules() {
    std::env::set_var("CASCADE_PYTHON", "sh");
    let root = PathBuf::from(format!("/tmp/cascade_kitproj_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("ws")).unwrap();
    let ws = root.join("ws");

    // Kit mẫu không có tool: không lỗi, chỉ báo chưa hỗ trợ.
    let bare = config(&root, root.join("bare"));
    let r = projects::projects(&bare, false).await.unwrap();
    assert!(!r.available && r.projects.is_empty());

    let cfg = config(&root, kit_with(&root, "kit", FAKE));
    let r = projects::projects(&cfg, false).await.unwrap();
    assert!(r.available);
    let names: Vec<&str> = r.projects.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["cascade/app", "Beta"], "tên tính từ gốc workspace, bỏ dòng in lẫn");
    assert_eq!(r.projects[1].changed, [".claude/settings.json"]);
    assert!(!ws.join("synced").exists(), "chế độ xem không được ghi");
    assert_eq!(fs::read_to_string(ws.join("env")).unwrap().trim(), "pyc=1", "không đẻ __pycache__ trong kit");

    projects::projects(&cfg, true).await.unwrap();
    assert!(ws.join("synced").exists(), "đồng bộ phải gọi tool không kèm --check");

    // Tool lỗi: trả Conflict kèm dòng cuối của stderr.
    let bad = config(&root, kit_with(&root, "bad", "echo 'chi tiết' >&2\necho 'KeyError: plugins' >&2\nexit 1\n"));
    match projects::projects(&bad, false).await {
        Err(AppError::Conflict(m)) => assert!(m.contains("KeyError: plugins"), "{m}"),
        other => panic!("cần Conflict, nhận {other:?}"),
    }
    std::env::remove_var("CASCADE_PYTHON");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn report_parser_handles_noise_and_outside_paths() {
    let root = Path::new("/w");
    let rows = parse_report(root, r#"[{"project_dir":"/elsewhere/Gamma"},{"project_dir":"/w/A","changed":["x"]}]"#).unwrap();
    assert_eq!(rows[0].name, "Gamma", "ngoài workspace thì dùng tên thư mục");
    assert!(rows[0].changed.is_empty());
    assert_eq!(rows[1].name, "A");
    assert!(parse_report(root, "không có json").is_err());
    assert!(parse_report(root, "[{\"sai\":1}]").is_err());
}
