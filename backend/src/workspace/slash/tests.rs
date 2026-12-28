use super::*;
use std::io::Write;

fn write_tmp(name: &str, content: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cascade_slash_test_{name}_{}.md", std::process::id()));
    let mut f = File::create(&path).unwrap();
    f.write_all(content.as_bytes()).unwrap();
    path
}

#[test]
fn parses_description_from_frontmatter() {
    let path = write_tmp("fm", "---\nname: foo\ndescription: Does the thing\n---\n# Foo\n");
    assert_eq!(parse_md_description(&path), "Does the thing");
    fs::remove_file(&path).ok();
}

#[test]
fn falls_back_to_first_heading_without_frontmatter() {
    let path = write_tmp("heading", "# Hello World\nbody text\n");
    assert_eq!(parse_md_description(&path), "Hello World");
    fs::remove_file(&path).ok();
}

#[test]
fn dedupes_by_name_and_source_then_ranks_ws_first() {
    let mk = |n: &str, s: &str, g: &str| item(n, "skill", s, g, String::new(), Some("p".into()));
    let mut items = vec![mk("plan", "ws", "ws"), mk("plan", "ws", "ws"), mk("plan", "claude", "claude")];
    dedupe_and_sort(&mut items, None);
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].source, "ws");
}

#[test]
fn cli_filter_outranks_other_clis_but_not_ws() {
    let mk = |n: &str, s: &str, g: &str| item(n, "skill", s, g, String::new(), Some("p".into()));
    let mut items = vec![mk("a", "codex", "codex"), mk("b", "ws", "ws"), mk("c", "claude", "claude"), mk("d", "shared", "ai")];
    dedupe_and_sort(&mut items, Some("claude"));
    let order: Vec<&str> = items.iter().map(|i| i.source.as_str()).collect();
    assert_eq!(order, vec!["ws", "claude", "codex", "shared"]);
}

#[test]
fn builtin_commands_ranked_above_plain_skills_for_matching_cli() {
    let mk = |n: &str, s: &str, g: &str| item(n, "skill", s, g, String::new(), Some("p".into()));
    let mut items = vec![mk("zzz", "claude", "claude")];
    items.extend(slash_builtins::builtin_commands(Some("claude")));
    dedupe_and_sort(&mut items, Some("claude"));
    assert_eq!(items[0].group, "cli");
}
#[test]
fn extracts_hints_for_skills_with_path_only() {
    let items = vec![
        item("code-review", "skill", "ws", "ws", String::new(), Some("/tmp/cr/SKILL.md".into())),
        item("plan", "command", "claude", "cli", String::new(), None),
    ];
    let hint = extract_slash_skill_hints("run /code-review and /plan now", &items).expect("hint present");
    assert!(hint.starts_with("[Slash Skills]"));
    assert!(hint.contains("code-review -> /tmp/cr/SKILL.md"));
    assert!(!hint.contains("plan ->"));
}
#[test]
fn no_hint_when_prompt_has_no_slash_match() {
    let items = vec![item("plan", "skill", "ws", "ws", String::new(), Some("p".into()))];
    assert!(extract_slash_skill_hints("hello world, no slashes here", &items).is_none());
}
#[test]
fn builtin_commands_filters_by_cli() {
    let agy = slash_builtins::builtin_commands(Some("agy"));
    assert_eq!(agy.len(), 10);
    assert!(agy.iter().all(|it| it.source == "agy" && it.group == "cli" && it.kind == "command"));
    assert_eq!(slash_builtins::builtin_commands(None).len(), 26);
}
#[test]
fn normalize_catalog_group_maps_known_categories() {
    assert_eq!(slash_builtins::normalize_catalog_group("AI, Machine Learning & LLM Engineering"), "ai");
    assert_eq!(slash_builtins::normalize_catalog_group("DevOps, Cloud, Git & Observability"), "devops");
    assert_eq!(slash_builtins::normalize_catalog_group("Dữ liệu & Cơ sở dữ liệu"), "backend");
    assert_eq!(slash_builtins::normalize_catalog_group("Nghiên cứu Khoa học, Toán & Thuật toán"), "other");
}
#[test]
fn discover_slash_items_adds_only_enabled_custom_skills_per_cli() {
    let mut cfg = AppConfig::from_env().expect("cfg");
    cfg.data_dir = std::env::temp_dir().join(format!("cascade_slash_skills_{}", std::process::id()));
    let _ = fs::remove_dir_all(&cfg.data_dir);
    fs::create_dir_all(cfg.data_dir.join("skills/mine")).unwrap();
    fs::write(cfg.data_dir.join("skills/mine/SKILL.md"), "---\nname: mine\ndescription: Của tôi\n---\n").unwrap();
    fs::write(cfg.data_dir.join("skills.json"), r#"{"skills":{"mine":{"clis":["claude"],"enabled":true,"updated_at":1}}}"#).unwrap();
    for cli in ["agy", "claude", "codex"] {
        let items = discover_slash_items(&cfg, None, Some(cli));
        assert!(items.iter().any(|it| it.kind == "command" && it.source == cli));
        let skills: Vec<&SlashItem> = items.iter().filter(|it| it.kind == "skill").collect();
        assert_eq!(skills.len(), usize::from(cli == "claude"), "{cli}");
        assert!(skills.iter().all(|it| it.name == "mine" && it.description == "Của tôi"
            && it.path.as_deref().is_some_and(|p| p.ends_with("active-skills/claude/mine/SKILL.md"))));
    }
    let _ = fs::remove_dir_all(&cfg.data_dir);
}
