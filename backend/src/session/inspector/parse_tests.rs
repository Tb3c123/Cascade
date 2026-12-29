use super::*;

/// Rút gọn từ kết quả thật của claude 2.1.358.
const REAL: &str = "## Context Usage

**Model:** claude-opus-5-6  
**Tokens:** 23.6k / 400k (6%)

### Estimated usage by category

| Category | Tokens | Percentage |
|----------|--------|------------|
| System prompt | 3k | 0.8% |
| System tools | 8.6k | 2.2% |
| MCP tools | 678 | 0.2% |
| MCP tools (deferred) | 36.5k | 9.1% |
| System tools (deferred) | 13.7k | 3.4% |
| Memory files | 1.3k | 0.3% |
| Skills | < 20 | 0.0% |
| Messages | — | — |
| Free space | 343.4k | 85.8% |
| Autocompact buffer | 33k | 8.3% |

### MCP Tools

| Tool | Server | Tokens |
|------|--------|--------|
| mcp__a_b__x | a_b | 631 |
| mcp__a_b__y | a_b | 1.9k |
| mcp__c__z | c | 85 |

### Memory Files

| Type | Path | Tokens |
|------|------|--------|
| User | /root/.claude/CLAUDE.md | 1.3k |
| Project | /w/a\\|b/CLAUDE.md | 1.2m |

### Skills

| Skill | Source | Tokens |
|-------|--------|--------|
| dataviz | Built-in | ~480 |
";

#[test]
fn numbers_in_every_unit() {
    for (raw, want) in [("8.6k", Some(8600)), ("1.2m", Some(1_200_000)), ("678", Some(678)), ("~480", Some(480)), ("< 20", Some(20)),
        ("1,234", Some(1234)), ("**23.6k**", Some(23_600)), ("12K tokens", Some(12_000)), ("0", Some(0)),
        ("—", None), ("-", None), ("", None), ("k", None), ("n/a", None), ("-5", None)] {
        assert_eq!(number(raw), want, "{raw}");
    }
}

#[test]
fn deferred_buffer_and_free_space_are_not_used_tokens() {
    let m = parse(REAL).unwrap();
    assert_eq!((m.used, m.window), (23_600, Some(400_000)));
    let used: Vec<_> = m.rows.iter().filter(|r| r.counts).map(|r| (r.kind.as_str(), r.tokens)).collect();
    assert_eq!(used, [("system_prompt", Some(3000)), ("system_tools", Some(8600)), ("mcp_tools", Some(678)),
        ("memory_files", Some(1300)), ("skills", Some(20)), ("messages", None)]);
    let rest: Vec<_> = m.rows.iter().filter(|r| !r.counts).map(|r| (r.kind.as_str(), r.label.as_str())).collect();
    assert_eq!(rest, [("free_space", "Còn trống"), ("autocompact_buffer", "Phần đệm tự nén")]);
    let deferred: Vec<_> = m.deferred.iter().map(|d| (d.name.as_str(), d.tokens)).collect();
    assert_eq!(deferred, [("Công cụ MCP", Some(36_500)), ("Công cụ hệ thống", Some(13_700))]);
}

#[test]
fn details_are_grouped_and_escaped_pipes_survive() {
    let m = parse(REAL).unwrap();
    let mcp: Vec<_> = m.mcp.iter().map(|i| (i.name.as_str(), i.tokens, i.note.as_deref().unwrap())).collect();
    assert_eq!(mcp, [("a_b", None, "2 công cụ · khoảng 2531 token nếu nạp hết"), ("c", None, "1 công cụ · khoảng 85 token nếu nạp hết")]);
    assert_eq!(m.memory[1], ("/w/a|b/CLAUDE.md".into(), "Project".into(), Some(1_200_000)));
    assert_eq!((m.skills[0].name.as_str(), m.skills[0].source.as_str(), m.skills[0].tokens), ("dataviz", "Built-in", Some(480)));
}

#[test]
fn if_all_were_loaded_column_is_never_added() {
    let text = "### Estimated usage by category
| Category | Tokens if all were loaded | Tokens |
|:--|--:|--:|
| MCP tools | 50k | 2k |
| Messages | 1k | 1k |
### MCP Tools
| Tool | Server | Tokens | Tokens if all were loaded |
|---|---|---|---|
| mcp__a__x | a | 2k | 2k |
| mcp__a__y | a | — | 48k |
";
    let m = parse(text).unwrap();
    assert_eq!((m.used, m.window), (3000, None), "thiếu dòng tổng thì cộng các nhóm");
    assert_eq!((m.mcp[0].tokens, m.mcp[0].note.as_deref()), (Some(2000), Some("2 công cụ · khoảng 50000 token nếu nạp hết")));
}

#[test]
fn a_changed_layout_is_reported() {
    for text in ["", "Context: 23.6k / 400k", "### Estimated usage by category\n- System prompt: 3k\n",
        "### Estimated usage by category\n| Category | Size |\n|--|--|\n| Messages | 3k |\n",
        "### Khác\n| Category | Tokens |\n|--|--|\n| Messages | 3k |\n"] {
        assert_eq!(parse(text), Err(CHANGED.to_string()), "{text}");
    }
}
