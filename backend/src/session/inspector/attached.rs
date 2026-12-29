//! Những gì Cascade gắn vào phiên của một CLI: MCP, skill, plugin và tệp ghi nhớ. Chỉ đọc tệp cấu hình, không chạy CLI.

use super::{estimate, Groups, Item, MemoryItem, PluginItem};
use crate::config::AppConfig;
use crate::db::thread_repo::ThreadRow;
use crate::mcp::{self, attach, presets::PRESETS, Active};
use crate::orchestrator::context_bridge::find_script;
use crate::skills::{self, Effective};
use std::io::Read;
use std::path::{Path, PathBuf};

pub const ON_OPEN: &str = "Chỉ nạp khi mở";
/// Tệp ghi nhớ lớn hơn mức này chỉ đọc phần đầu.
const MAX_READ: u64 = 1024 * 1024;

/// Lượt từ máy khác không được gắn gì của máy này nên trả danh sách trống.
pub fn groups(cfg: &AppConfig, thread: &ThreadRow, cli: &str) -> Groups {
    if thread.is_remote_run { return Groups::default(); }
    let servers = servers(cfg, cli, thread.workspace_id.as_deref());
    let managed = skills::effective_skills(cfg);
    Groups {
        plugins: plugins(cfg, cli, &servers, &managed),
        skills: skill_items(cfg, thread, cli, &managed),
        mcp: mcp_items(cfg, &servers),
        memory: memory(cfg, thread, cli),
        deferred: vec![],
    }
}

fn servers(cfg: &AppConfig, cli: &str, ws: Option<&str>) -> Vec<Active> {
    match cli {
        "claude" => mcp::active_for_workspace(cfg, "claude", ws),
        "codex" => attach::codex_usable_for(cfg, ws).0,
        // agy chỉ có cấu hình MCP toàn cục.
        _ => mcp::active(cfg, cli),
    }
}

fn mcp_items(cfg: &AppConfig, servers: &[Active]) -> Vec<Item> {
    let item = |id: &str, name: &str, source: &str| Item { id: id.into(), name: name.into(), source: source.into(), ..Item::default() };
    let mut out = Vec::new();
    if find_script().is_some() { out.push(item("cascade_context", "Cascade context", "Hệ thống")); }
    if !crate::api::integrations::stitch::load_stitch_key(cfg).is_empty() { out.push(item("mcp-stitch", "Stitch", "Hệ thống")); }
    out.extend(servers.iter().map(|a| {
        let source = if a.id.starts_with("plg-") { "Plugin" } else if PRESETS.iter().any(|p| p.id == a.id) { "Danh mục" } else { "Tùy chỉnh" };
        item(&a.id, &a.name, source)
    }));
    out
}

/// Skill chọn cho chat, rồi tới skill đang bật cho CLI này.
fn skill_items(cfg: &AppConfig, thread: &ThreadRow, cli: &str, managed: &[Effective]) -> Vec<Item> {
    let item = |slug: &str, source: &str| Item {
        id: slug.into(), name: slug.into(), source: source.into(), note: Some(ON_OPEN.into()), tokens: None,
    };
    let mut out: Vec<Item> = thread.skills.iter().filter(|s| skills::resolve(cfg, managed, cli, s).is_some()).map(|s| item(s, "Chat")).collect();
    for s in managed.iter().filter(|s| s.on(cli) && s.content.is_some()) {
        if !out.iter().any(|i| i.id == s.slug) { out.push(item(&s.slug, s.source.category())); }
    }
    out
}

/// Plugin đã cài và đang bật cho CLI này. Chỉ đếm phần thật sự có hiệu lực; không kèm token để khỏi tính hai lần.
fn plugins(cfg: &AppConfig, cli: &str, servers: &[Active], managed: &[Effective]) -> Vec<PluginItem> {
    crate::plugins::store::load(cfg).plugins.into_iter().filter(|(_, p)| p.enabled).filter_map(|(id, p)| {
        let mine = |a: &&Active| p.manifest.mcp.iter().any(|m| crate::plugins::mcp::mcp_id(&id, &m.name) == a.id);
        let mcp_count = servers.iter().filter(mine).count();
        let skills_count = managed.iter().filter(|s| s.on(cli) && s.content.is_some() && s.plugin_id.as_ref() == Some(&id)).count();
        let here = mcp_count > 0 || p.clis.iter().any(|c| c == cli);
        here.then(|| PluginItem { name: p.manifest.name.clone(), id, skills_count, mcp_count })
    }).collect()
}

fn read(path: &Path) -> String {
    let mut buf = Vec::new();
    if let Ok(f) = std::fs::File::open(path) { let _ = f.take(MAX_READ).read_to_end(&mut buf); }
    String::from_utf8_lossy(&buf).into_owned()
}

/// `loaded`: CLI tự nạp lúc mở phiên. Các tệp còn lại chỉ vào ngữ cảnh khi model mở ra đọc.
fn memory(cfg: &AppConfig, thread: &ThreadRow, cli: &str) -> Vec<MemoryItem> {
    let cwd = thread.workspace_path.as_deref().map(Path::new);
    let here = |name: &str| cwd.map(|d| d.join(name));
    let home = match cli {
        "claude" => cfg.claude_home.join("CLAUDE.md"),
        "codex" => cfg.codex_home.join("AGENTS.md"),
        _ => cfg.claude_home.parent().unwrap_or(Path::new("/root")).join(".gemini/GEMINI.md"),
    };
    // claude chỉ nạp AGENTS*.md khi CLAUDE.md của dự án gọi `@AGENTS.md`.
    let imports = if cli == "claude" { here("CLAUDE.md").map(|p| read(&p)).unwrap_or_default() } else { String::new() };
    let imported = |name: &str| imports.split_whitespace().any(|w| w.trim_start_matches('@') == name && w.starts_with('@'));
    let mut files: Vec<(Option<PathBuf>, bool)> = vec![(Some(home), true)];
    match cli {
        "claude" => files.push((here("CLAUDE.md"), true)),
        "agy" => files.push((here("GEMINI.md"), true)),
        _ => {}
    }
    files.push((here("AGENTS.md"), cli != "claude" || imported("AGENTS.md")));
    files.push((here("AGENTS.local.md"), imported("AGENTS.local.md")));
    files.push((here("memory/MEMORY.md"), false));
    let ws = thread.workspace_id.as_deref().unwrap_or("sandbox");
    files.push((Some(cfg.data_dir.join("workspaces").join(ws).join("context.md")), false));
    files.into_iter().filter_map(|(path, loaded)| {
        let path = path.filter(|p| p.is_file())?;
        Some(MemoryItem {
            name: path.file_name()?.to_string_lossy().into_owned(),
            tokens: loaded.then(|| estimate::tokens(&read(&path))),
            path: path.to_string_lossy().into_owned(),
            loaded, note: (!loaded).then(|| ON_OPEN.into()),
        })
    }).collect()
}
