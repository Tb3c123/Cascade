//! Đọc `${VAR}` trong chuỗi của plugin. Không bao giờ đọc env của máy chủ.

pub const ROOT: &str = "CLAUDE_PLUGIN_ROOT";

pub fn env_name(s: &str) -> bool {
    (1..=64).contains(&s.len()) && !s.starts_with(|c: char| c.is_ascii_digit()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Thay mọi `${TÊN}` một lượt (giá trị thay vào không bị đọc lại). `None`: cú pháp lạ hoặc thiếu giá trị.
pub fn expand(s: &str, mut value: impl FnMut(&str) -> Option<String>) -> Option<String> {
    let (mut out, mut rest) = (String::new(), s);
    while let Some(at) = rest.find("${") {
        out.push_str(&rest[..at]);
        let end = rest[at + 2..].find('}')?;
        let name = &rest[at + 2..at + 2 + end];
        if !env_name(name) { return None; }
        out.push_str(&value(name)?);
        rest = &rest[at + 3 + end..];
    }
    out.push_str(rest);
    Some(out)
}

/// Tên các biến trong `s`; `None` khi cú pháp chưa hỗ trợ.
pub fn names(s: &str) -> Option<Vec<String>> {
    let mut found = Vec::new();
    expand(s, |n| { found.push(n.to_string()); Some(String::new()) })?;
    Some(found)
}

/// `npx -y <gói>` không ghim đúng một phiên bản.
pub fn unpinned_npx(command: &str, args: &[String]) -> bool {
    if command.rsplit('/').next() != Some("npx") || !args.iter().any(|a| a == "-y" || a == "--yes") { return false; }
    let mut package = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "-p" || a == "--package" { package = it.next().map(String::as_str); break; }
        if let Some(p) = a.strip_prefix("--package=") { package = Some(p); break; }
        if !a.starts_with('-') { package = Some(a); break; }
    }
    let Some(p) = package.filter(|p| !p.starts_with(['.', '/', '$'])) else { return false };
    let version = p.get(1..).and_then(|t| t.rsplit_once('@')).map_or("", |x| x.1);
    let core = version.split(['-', '+']).next().unwrap_or("");
    let exact = core.split('.').count() == 3 && core.split('.').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    !exact
}
