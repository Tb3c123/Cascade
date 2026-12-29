//! Đọc bảng markdown của `claude -p /context`. Cột tìm theo tên, nên thêm cột hay đổi thứ tự vẫn đọc đúng;
//! không còn nhận ra bảng phân rã thì báo lỗi chứ không đoán.

use super::Item;

pub const CHANGED: &str = "claude đã đổi dạng bảng /context nên chưa đọc được phân rã.";

/// Một dòng của bảng phân rã. `counts`: tính vào phần đã dùng.
#[derive(Clone, Debug, PartialEq)]
pub struct Row { pub kind: String, pub label: String, pub tokens: Option<i64>, pub counts: bool }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Measured {
    pub used: i64,
    pub window: Option<i64>,
    pub rows: Vec<Row>,
    pub deferred: Vec<Item>,
    /// Gộp theo server.
    pub mcp: Vec<Item>,
    pub skills: Vec<Item>,
    /// `(đường dẫn, loại, token)`
    pub memory: Vec<(String, String, Option<i64>)>,
}

/// `8.6k`, `1.2m`, `678`, `~480`, `1,234`, `< 20` (lấy cận trên); `—` là không có số.
pub fn number(raw: &str) -> Option<i64> {
    let s: String = raw.to_ascii_lowercase().replace("tokens", "").chars().filter(|c| !matches!(c, '*' | '`' | '~' | '<' | ',' | ' ')).collect();
    let (digits, unit) = match s.as_bytes().last()? { b'k' => (&s[..s.len() - 1], 1e3), b'm' => (&s[..s.len() - 1], 1e6), _ => (s.as_str(), 1.0) };
    if !digits.bytes().all(|b| b.is_ascii_digit() || b == b'.') { return None; }
    digits.parse::<f64>().ok().map(|n| (n * unit).round() as i64)
}

/// Ô của một dòng bảng; `\|` là ký tự thường.
fn cells(line: &str) -> Option<Vec<String>> {
    let inner = line.trim().strip_prefix('|')?.replace("\\|", "\u{1}");
    let inner = inner.strip_suffix('|').unwrap_or(&inner);
    Some(inner.split('|').map(|c| c.trim().trim_matches('`').replace('\u{1}', "|")).collect())
}

/// Các dòng của mọi bảng: `(tiêu đề mục, tên cột, ô)`, tất cả tên đã viết thường.
fn tables(text: &str) -> Vec<(String, Vec<String>, Vec<String>)> {
    let (mut section, mut cols, mut out) = (String::new(), None::<Vec<String>>, Vec::new());
    for line in text.lines() {
        if line.trim_start().starts_with('#') { section = line.trim_matches(|c: char| c == '#' || c.is_whitespace()).to_lowercase(); }
        let Some(row) = cells(line) else { cols = None; continue };
        if row.iter().all(|c| !c.is_empty() && c.chars().all(|x| matches!(x, '-' | ':'))) { continue; }
        match &cols {
            None => cols = Some(row.iter().map(|c| c.to_lowercase()).collect()),
            Some(c) => out.push((section.clone(), c.clone(), row)),
        }
    }
    out
}

fn label(name: &str) -> &str {
    match name.to_lowercase().as_str() {
        "system prompt" => "Prompt hệ thống",
        "system tools" => "Công cụ hệ thống",
        "mcp tools" => "Công cụ MCP",
        "mcp server instructions" => "Hướng dẫn của MCP",
        "custom agents" => "Agent tùy chỉnh",
        "memory files" => "Tệp ghi nhớ",
        "messages" => "Hội thoại",
        "autocompact buffer" => "Phần đệm tự nén",
        "free space" => "Còn trống",
        _ => name,
    }
}

pub fn parse(text: &str) -> Result<Measured, String> {
    let mut m = Measured::default();
    let mut servers: Vec<(String, i64, i64, usize)> = Vec::new();
    let mut has_all = false;
    for (section, cols, row) in tables(text) {
        let col = |name: &str| cols.iter().position(|c| c == name).and_then(|i| row.get(i)).map_or("", String::as_str);
        // "Tokens if all were loaded" là giả định, không phải phần đang chiếm.
        let all = cols.iter().position(|c| c.contains("if all")).and_then(|i| row.get(i));
        let tokens = number(col("tokens"));
        if section.contains("usage by category") {
            let name = col("category");
            if name.is_empty() || !cols.iter().any(|c| c == "tokens") { continue; }
            if let Some(what) = name.strip_suffix("(deferred)") {
                m.deferred.push(Item { name: label(what.trim()).into(), tokens, ..Item::default() });
                continue;
            }
            let kind = name.to_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "_");
            let counts = !kind.contains("buffer") && !kind.starts_with("free");
            m.rows.push(Row { kind, label: label(name).into(), tokens, counts });
        } else if section.starts_with("mcp tools") {
            has_all |= all.is_some();
            let server = Some(col("server")).filter(|s| !s.is_empty()).or_else(|| col("tool").split("__").nth(1)).unwrap_or("");
            if server.is_empty() { continue; }
            let at = servers.iter().position(|s| s.0 == server).unwrap_or_else(|| { servers.push((server.into(), 0, 0, 0)); servers.len() - 1 });
            let s = &mut servers[at];
            *s = (s.0.clone(), s.1 + tokens.unwrap_or(0), s.2 + all.and_then(|a| number(a)).unwrap_or(0), s.3 + 1);
        } else if section.starts_with("memory files") && !col("path").is_empty() {
            m.memory.push((col("path").into(), col("type").into(), tokens));
        } else if section.starts_with("skills") && !col("skill").is_empty() {
            m.skills.push(Item { id: col("skill").into(), name: col("skill").into(), source: col("source").into(), tokens, note: None });
        }
    }
    let sum: i64 = m.rows.iter().filter(|r| r.counts).filter_map(|r| r.tokens).sum();
    if sum == 0 { return Err(CHANGED.into()); }
    let head = text.lines().find_map(|l| l.trim().strip_prefix("**Tokens:**")).and_then(|l| l.split_once('/'));
    m.used = head.and_then(|(used, _)| number(used)).unwrap_or(sum);
    m.window = head.and_then(|(_, w)| number(w.split('(').next()?)).filter(|n| *n > 0);
    // Có công cụ chờ nạp mà bảng chỉ có một cột số: số đó gồm cả phần chưa nạp nên không ghi là đang chiếm.
    let mixed = !has_all && m.deferred.iter().any(|d| d.name == label("mcp tools"));
    m.mcp = servers.into_iter().map(|(name, now, all, count)| {
        let full = if mixed { now } else { all };
        let extra = if full > 0 { format!(" · khoảng {full} token nếu nạp hết") } else { String::new() };
        Item { id: name.clone(), name, source: String::new(), tokens: (!mixed).then_some(now), note: Some(format!("{count} công cụ{extra}")) }
    }).collect();
    Ok(m)
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod tests;
