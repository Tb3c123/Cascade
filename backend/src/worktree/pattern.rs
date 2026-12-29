//! Đọc `.worktreeinclude` và khớp mẫu glob. `*` khớp trong một cấp, `**` khớp nhiều cấp;
//! mẫu có `*` mà không có `/` thì khớp ở mọi cấp, còn lại tính từ gốc repo.
use super::git::run;
use std::path::{Component, Path};

const MAX_GLOBS: usize = 50;

#[derive(Debug, Default)]
pub struct Include {
    pub literals: Vec<String>,
    pub globs: Vec<String>,
}

fn safe(rel: &str) -> bool {
    !rel.is_empty() && !rel.chars().any(char::is_control)
        && Path::new(rel).components().all(|c| matches!(c, Component::Normal(_)))
}

pub fn parse(text: &str) -> Include {
    let mut out = Include::default();
    for line in text.lines().map(|l| l.trim().trim_end_matches('/')) {
        if line.starts_with('#') || !safe(line) { continue; }
        if !line.contains('*') {
            out.literals.push(line.to_string());
        } else if out.globs.len() < MAX_GLOBS {
            out.globs.push(line.to_string());
        } else {
            tracing::warn!(".worktreeinclude: quá {MAX_GLOBS} mẫu, bỏ qua {line}");
        }
    }
    out
}

/// So một cấp đường dẫn với một cấp mẫu (chỉ có ký tự đại diện `*`).
fn segment(pat: &[u8], name: &[u8]) -> bool {
    let (mut p, mut n, mut star) = (0, 0, None);
    while n < name.len() {
        if pat.get(p) == Some(&b'*') {
            star = Some((p, n));
            p += 1;
        } else if pat.get(p) == Some(&name[n]) {
            (p, n) = (p + 1, n + 1);
        } else if let Some((sp, sn)) = star {
            (p, n, star) = (sp + 1, sn + 1, Some((sp, sn + 1)));
        } else {
            return false;
        }
    }
    pat[p..].iter().all(|c| *c == b'*')
}

pub fn matches(pattern: &str, path: &str) -> bool {
    let mut pat: Vec<&str> = pattern.split('/').collect();
    if pat.len() == 1 && pattern.contains('*') { pat.insert(0, "**"); }
    let parts: Vec<&str> = path.split('/').collect();
    // `row[j]`: phần mẫu đã xét khớp đúng `j` cấp đầu của đường dẫn.
    let mut row = vec![false; parts.len() + 1];
    row[0] = true;
    for p in pat {
        let mut next = vec![false; parts.len() + 1];
        if p == "**" {
            let mut seen = false;
            for (j, slot) in next.iter_mut().enumerate() { seen |= row[j]; *slot = seen; }
        } else {
            for j in 0..parts.len() { next[j + 1] = row[j] && segment(p.as_bytes(), parts[j].as_bytes()); }
        }
        row = next;
    }
    row[parts.len()]
}

/// Đường dẫn git bỏ qua khớp một trong các mẫu, đã sắp xếp (cha đứng trước con). Git gộp thư mục
/// bị bỏ qua hoàn toàn thành một mục nên mẫu không với được vào bên trong (không tự duyệt cây).
pub fn candidates(repo: &Path, globs: &[String]) -> Vec<String> {
    if globs.is_empty() { return Vec::new(); }
    let args = ["ls-files", "--others", "--ignored", "--exclude-standard", "--directory", "-z"];
    let list = run(repo, &args).unwrap_or_else(|e| { tracing::warn!("git ls-files: {e}"); String::new() });
    let mut out: Vec<String> = list.split('\0').map(|p| p.trim_end_matches('/'))
        .filter(|p| safe(p) && globs.iter().any(|g| matches(g, p))).map(String::from).collect();
    out.sort();
    out.dedup();
    out
}
