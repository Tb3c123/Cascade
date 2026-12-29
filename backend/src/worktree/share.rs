//! Nối symlink các tệp không nằm trong git (luật agent riêng máy, `.ai/`, `node_modules`, `.env`)
//! từ thư mục chính vào worktree. Đọc thêm đường dẫn trong `.worktreeinclude` (mỗi dòng một đường dẫn
//! tương đối hoặc mẫu `*`/`**`, xem `pattern`). Chỉ nối đường dẫn git bỏ qua và chưa có trong worktree.
use super::pattern;
use crate::storage::protect::is_oracle_path;
use std::fs;
use std::io::Write;
use std::path::Path;

const DEFAULTS: &[&str] = &[
    ".ai", "AGENTS.local.md", "project.yaml", "memory", ".agents", ".agent", ".claude/agents",
    ".claude/commands", ".claude/rules", ".claude/skills", ".claude/settings.local.json", ".env",
    "node_modules", "frontend/node_modules",
];

const MAX_GLOB_LINKS: usize = 200;

/// Thoát ký tự đại diện để tên tệp thật không biến thành mẫu trong `info/exclude`.
fn literal(rel: &str) -> String {
    rel.chars().flat_map(|c| matches!(c, '*' | '?' | '[' | '\\').then_some('\\').into_iter().chain([c])).collect()
}

/// Thêm `/<đường dẫn>` vào `info/exclude` chung để symlink không hiện thành tệp mới
/// (mẫu `.ai/` trong `.gitignore` chỉ khớp thư mục, không khớp symlink).
fn exclude(git_dir: &Path, rels: &[String]) {
    let path = git_dir.join("info/exclude");
    let have = fs::read_to_string(&path).unwrap_or_default();
    let missing: Vec<String> = rels.iter().map(|r| format!("/{}", literal(r))).filter(|p| !have.lines().any(|l| l.trim() == p)).collect();
    if missing.is_empty() {
        return;
    }
    let _ = fs::create_dir_all(git_dir.join("info"));
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let head = if have.is_empty() || have.ends_with('\n') { "" } else { "\n" };
        let _ = write!(f, "{head}# Cascade worktree\n{}\n", missing.join("\n"));
    }
}

/// Mục từ `.worktreeinclude`: nguồn thật phải nằm trong kho và không thuộc OracleAgent.
fn allowed(repo: &Path, src: &Path, worktree: &Path) -> bool {
    let (Ok(root), Ok(real), Ok(wt)) = (fs::canonicalize(repo), fs::canonicalize(src), fs::canonicalize(worktree)) else {
        return false;
    };
    // `wt.starts_with(real)`: nối thư mục chứa chính worktree sẽ tạo vòng lặp.
    real.starts_with(&root) && !wt.starts_with(&real) && !is_oracle_path(src)
}

fn link(src: &Path, dst: &Path, worktree: &Path) -> bool {
    if fs::symlink_metadata(src).is_err() || fs::symlink_metadata(dst).is_ok() {
        return false;
    }
    // Tổ tiên gần nhất đang có của đích phải nằm trong worktree, không đi xuyên symlink ra ngoài.
    let near = dst.ancestors().skip(1).find(|a| fs::symlink_metadata(a).is_ok());
    let inside = near.and_then(|a| fs::canonicalize(a).ok()).zip(fs::canonicalize(worktree).ok())
        .is_some_and(|(a, wt)| a.starts_with(wt));
    if !inside || dst.parent().is_some_and(|p| fs::create_dir_all(p).is_err()) {
        return false;
    }
    #[cfg(unix)]
    return std::os::unix::fs::symlink(src, dst).is_ok();
    #[cfg(windows)]
    return if src.is_dir() {
        std::os::windows::fs::symlink_dir(src, dst).is_ok()
    } else {
        std::os::windows::fs::symlink_file(src, dst).is_ok()
    };
}

/// Trả danh sách đường dẫn đã nối.
pub fn link_shared(repo: &Path, worktree: &Path) -> Vec<String> {
    let include = pattern::parse(&fs::read_to_string(repo.join(".worktreeinclude")).unwrap_or_default());
    let fixed = DEFAULTS.iter().map(|s| (s.to_string(), false)).chain(include.literals.into_iter().map(|s| (s, true)));
    let mut linked: Vec<String> = Vec::new();
    for (rel, listed) in fixed {
        let (src, dst) = (repo.join(&rel), worktree.join(&rel));
        // Chỉ nối thứ git bỏ qua: tệp mới chưa commit thuộc về thư mục chính, không chia sẻ.
        let ignored = super::git::run(repo, &["check-ignore", "-q", &rel]).is_ok();
        if ignored && (!listed || allowed(repo, &src, worktree)) && link(&src, &dst, worktree) {
            linked.push(rel);
        }
    }
    let mut globbed = 0;
    for rel in pattern::candidates(repo, &include.globs) {
        if globbed >= MAX_GLOB_LINKS {
            tracing::warn!(".worktreeinclude: đã đủ {MAX_GLOB_LINKS} symlink từ mẫu, bỏ phần còn lại");
            break;
        }
        // Đã nối thư mục cha thì mục con đã có sẵn qua symlink.
        if linked.iter().any(|l| Path::new(&rel).starts_with(l)) { continue; }
        let (src, dst) = (repo.join(&rel), worktree.join(&rel));
        if allowed(repo, &src, worktree) && link(&src, &dst, worktree) {
            linked.push(rel);
            globbed += 1;
        }
    }
    exclude(&repo.join(".git"), &linked);
    linked
}
