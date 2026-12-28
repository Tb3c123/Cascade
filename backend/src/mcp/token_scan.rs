//! Quét token trần trong `args`/`url` (hàm thuần). Chỉ trả loại và vị trí, không bao giờ trả giá trị.

use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TokenWarning {
    pub kind: &'static str,
    pub location: String,
}

const PREFIXES: [&str; 9] = ["sk-", "ghp_", "gho_", "github_pat_", "AIza", "xoxb-", "xoxp-", "glpat-", "Bearer "];
const FLAGS: [&str; 3] = ["--api-key", "--token", "--secret"];
const MIN: usize = 16;

fn placeholder(v: &str) -> bool { v.starts_with('$') || v.contains("${") || v.starts_with('<') || v.contains("YOUR_") }

fn word(c: char) -> bool { c.is_ascii_alphanumeric() || c == '-' || c == '_' }

/// Tiền tố khóa đứng ở đầu từ, theo sau ít nhất `MIN` ký tự khóa.
fn has_prefix(s: &str) -> bool {
    PREFIXES.iter().any(|p| s.match_indices(p).any(|(i, _)| {
        if s[..i].chars().next_back().is_some_and(word) { return false; }
        let rest: String = s[i + p.len()..].chars().take_while(|c| word(*c) || ".~+/=".contains(*c)).collect();
        rest.len() >= MIN && !rest.contains("YOUR_")
    }))
}

fn url_kinds(s: &str) -> Vec<&'static str> {
    let Some((_, rest)) = s.split_once("://") else { return vec![] };
    let mut out = Vec::new();
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let pass = authority.rsplit_once('@').and_then(|(user, _)| user.split_once(':'));
    if pass.is_some_and(|(_, p)| !p.is_empty() && !placeholder(p)) { out.push("url_userinfo"); }
    let query = rest.split_once('?').map_or("", |(_, q)| q.split('#').next().unwrap_or(""));
    let secret = |(k, v): (&str, &str)| ["key", "token", "api_key"].contains(&k.to_ascii_lowercase().as_str()) && !v.is_empty() && !placeholder(v);
    if query.split('&').filter_map(|p| p.split_once('=')).any(secret) { out.push("url_query"); }
    out
}

fn check(s: &str, location: &str, out: &mut Vec<TokenWarning>) {
    let kinds = has_prefix(s).then_some("token_prefix").into_iter().chain(url_kinds(s));
    out.extend(kinds.map(|kind| TokenWarning { kind, location: location.to_string() }));
}

pub fn scan(args: &[String], url: &str) -> Vec<TokenWarning> {
    let mut out = Vec::new();
    for (i, a) in args.iter().enumerate() {
        let location = format!("args[{i}]");
        let before = out.len();
        check(a, &location, &mut out);
        let after_flag = i > 0 && FLAGS.contains(&args[i - 1].as_str());
        let looks_secret = a.len() >= MIN && !a.starts_with('-') && !a.contains(char::is_whitespace) && !placeholder(a);
        if out.len() == before && after_flag && looks_secret { out.push(TokenWarning { kind: "flag_value", location }); }
    }
    check(url, "url", &mut out);
    out
}
