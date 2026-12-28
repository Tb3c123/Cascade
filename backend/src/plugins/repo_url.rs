//! Chỉ nhận `https://github.com/<owner>/<repo>`; mọi dạng khác bị từ chối.

use crate::error::AppError;

#[derive(Debug, PartialEq, Eq)]
pub struct Repo {
    pub url: String,
    pub plugin_id: String,
    pub repo: String,
}

fn bad() -> AppError {
    AppError::BadRequest("Chỉ nhận địa chỉ dạng https://github.com/<owner>/<repo> (không nhánh, không tham số).".into())
}

fn segment(s: &str, dots: bool) -> bool {
    (1..=100).contains(&s.len())
        && !s.starts_with(['-', '.'])
        && !s.contains("..")
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || (dots && (b == b'_' || b == b'.')))
}

/// Chuỗi `[a-z0-9-]` không có '-' ở đầu/cuối hay lặp, tối đa `max` ký tự.
pub fn slugify(s: &str, max: usize) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.truncate(max);
    out.trim_end_matches('-').to_string()
}

pub fn parse(raw: &str) -> Result<Repo, AppError> {
    let rest = raw.trim().strip_prefix("https://github.com/").ok_or_else(bad)?;
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    let (owner, name) = rest.split_once('/').ok_or_else(bad)?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    // `.github` là tên repo hợp lệ của GitHub nhưng không thể là plugin, nên chặn luôn dấu chấm đầu.
    if !segment(owner, false) || !segment(name, true) { return Err(bad()); }
    let plugin_id = slugify(&format!("{owner}-{name}"), 48);
    if plugin_id.is_empty() { return Err(bad()); }
    Ok(Repo { url: format!("https://github.com/{owner}/{name}"), plugin_id, repo: name.to_string() })
}
