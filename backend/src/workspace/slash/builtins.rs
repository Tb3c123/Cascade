//! Hardcoded built-in slash commands for the 3 CLIs, plus CATALOG.md group mapping.
use super::SlashItem;

fn cmd(name: &str, source: &str, desc: &str) -> SlashItem {
    SlashItem {
        name: name.to_string(),
        kind: "command".to_string(),
        source: source.to_string(),
        description: desc.to_string(),
        path: None,
        group: "cli".to_string(),
    }
}

const AGY: &[(&str, &str)] = &[
    ("plan", "Draft an implementation plan before coding."),
    ("swarm", "Run a multi-agent swarm on a task."),
    ("grill-me", "Stress-test your proposal with tough questions."),
    ("compact", "Compact conversation context to save tokens."),
    ("boost", "Boost effort/model for a harder task."),
    ("goal", "Set or review the current session goal."),
    ("teamwork", "Coordinate multiple agents on shared work."),
    ("learn", "Capture a learning into persistent memory."),
    ("browser", "Open a browser-driven agent session."),
    ("schedule", "Schedule a recurring or one-time agent run."),
];

const CLAUDE: &[(&str, &str)] = &[
    ("plan", "Draft an implementation plan before coding."),
    ("compact", "Compact conversation context to save tokens."),
    ("clear", "Clear the current conversation context."),
    ("cost", "Show token usage and cost for this session."),
    ("doctor", "Diagnose Claude Code installation issues."),
    ("init", "Initialize a CLAUDE.md for this project."),
    ("memory", "View or edit persistent memory."),
    ("model", "Switch the active model."),
    ("review", "Review a pull request or diff."),
    ("usage", "Show plan usage and rate limits."),
];

const CODEX: &[(&str, &str)] = &[
    ("compact", "Compact conversation context to save tokens."),
    ("diff", "Show the current working diff."),
    ("init", "Initialize AGENTS.md for this project."),
    ("model", "Switch the active model."),
    ("review", "Review the current diff."),
    ("status", "Show session and account status."),
];

pub fn builtin_commands(cli_filter: Option<&str>) -> Vec<SlashItem> {
    let sets: Vec<(&str, &[(&str, &str)])> = match cli_filter {
        Some("agy") => vec![("agy", AGY)],
        Some("claude") => vec![("claude", CLAUDE)],
        Some("codex") => vec![("codex", CODEX)],
        _ => vec![("agy", AGY), ("claude", CLAUDE), ("codex", CODEX)],
    };
    sets.into_iter()
        .flat_map(|(src, cmds)| cmds.iter().map(move |(n, d)| cmd(n, src, d)))
        .collect()
}

pub fn normalize_catalog_group(category: &str) -> String {
    let c = category.to_lowercase();
    let has = |s: &str| c.contains(s);
    let group = if has("kiến trúc") || has("quy trình") || has("sản phẩm") {
        "arch"
    } else if has("dữ liệu") || has("cơ sở dữ liệu") || has("database") {
        "backend"
    } else if has("giao diện") || has("ui/ux") || has("ngôn ngữ") || has("web") || has("mobile") {
        "frontend"
    } else if has("kiểm thử") || has("debug") || has("chất lượng") || has("test") {
        "qa"
    } else if has("bảo mật") || has("security") {
        "security"
    } else if has("devops") || has("cloud") || has("git") || has("observability") {
        "devops"
    } else if has("tài liệu") || has("docs") {
        "docs"
    } else if has("ai") || has("machine learning") || has("llm") {
        "ai"
    } else {
        "other"
    };
    group.to_string()
}
