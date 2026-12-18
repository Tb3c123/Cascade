//! Thư viện kit: luật, skill (có hay thiếu SKILL.md), 11 vai trò; không lộ HOST.md.

use cascade_server::config::AppConfig;
use cascade_server::kit::library::{self, Doc};
use std::fs;
use std::path::{Path, PathBuf};

fn write(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

fn config(root: &Path) -> AppConfig {
    AppConfig {
        port: 0, db_path: root.join("c.db"), data_dir: root.join("data"), workspace_root: root.join("ws"),
        shared_dir: root.join("kit"), claude_home: root.join(".claude"), codex_home: root.join(".codex"),
        agy_bin: "none".into(), claude_bin: "none".into(), codex_bin: "none".into(),
        cookie_secure: false, static_dir: None, master_key: [7u8; 32],
    }
}

#[test]
fn library_lists_rules_skills_and_roles() {
    let root = PathBuf::from(format!("/tmp/cascade_kit_lib_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let kit = root.join("kit");
    write(&kit.join("templates/DEV_TEAM_RULES.md"), "> ghi chú\n# Luật nhóm\n");
    write(&kit.join("templates/A_NO_TITLE.md"), "không có tiêu đề\n");
    write(&kit.join("templates/cli.json"), "{}");
    write(&kit.join("memory/USER.md"), "# Quy tắc PO\n");
    write(&kit.join("memory/HOST.md"), "# Máy\n");
    write(&kit.join("dev_skills/CATALOG.md"), "## 1. Nhóm\n| Skill | Ý |\n| :-- | :-- |\n| `co-that` | Có tệp |\n| `thieu` | Thiếu tệp |\n");
    write(&kit.join("dev_skills/co-that/SKILL.md"), "---\nname: co-that\n---\n");

    let lib = library::library(&config(&root)).unwrap();
    assert_eq!(lib.rules, vec![
        Doc { path: "templates/A_NO_TITLE.md".into(), title: "A_NO_TITLE.md".into() },
        Doc { path: "templates/DEV_TEAM_RULES.md".into(), title: "Luật nhóm".into() },
        Doc { path: "memory/USER.md".into(), title: "Quy tắc PO".into() },
    ]);
    let skills: Vec<(&str, bool)> = lib.skills.iter().map(|s| (s.slug.as_str(), s.exists)).collect();
    assert_eq!(skills, vec![("co-that", true), ("thieu", false)]);
    assert_eq!(lib.skills[0].category, "1. Nhóm");
    assert_eq!(lib.agents.len(), 11);
    assert_eq!(lib.agents[0].id, "dev-pm-lead");
    assert_eq!(lib.agents_doc.as_deref(), Some("templates/DEV_TEAM_RULES.md"));

    fs::remove_file(kit.join("templates/DEV_TEAM_RULES.md")).unwrap();
    assert_eq!(library::library(&config(&root)).unwrap().agents_doc, None);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn library_of_missing_kit_is_empty_not_error() {
    let root = PathBuf::from(format!("/tmp/cascade_kit_lib_none_{}", std::process::id()));
    let lib = library::library(&config(&root)).unwrap();
    assert!(lib.rules.is_empty() && lib.skills.is_empty() && lib.agents_doc.is_none());
    assert_eq!(lib.agents.len(), 11);
}
