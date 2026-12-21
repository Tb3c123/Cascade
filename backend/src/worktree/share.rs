//! Nối symlink các tệp không nằm trong git (luật agent riêng máy, `.ai/`, `node_modules`, `.env`)
//! từ thư mục chính vào worktree. Đọc thêm đường dẫn trong `.worktreeinclude` (mỗi dòng một đường dẫn
//! tương đối, bỏ qua dòng `#`; chưa hỗ trợ mẫu `*`). Chỉ nối đường dẫn git bỏ qua và chưa có trong worktree.
use std::fs;
use std::io::Write;
use std::path::Path;

const DEFAULTS: &[&str] = &[
    ".ai", "AGENTS.local.md", "project.yaml", "memory", ".agents", ".agent", ".claude/agents",
    ".claude/commands", ".claude/rules", ".claude/skills", ".claude/settings.local.json", ".env",
    "node_modules", "frontend/node_modules",
];

fn safe(rel: &str) -> bool {
    !rel.is_empty() && !rel.starts_with('/') && !rel.contains('*')
        && Path::new(rel).components().all(|c| matches!(c, std::path::Component::Normal(_)))
}

fn include_list(repo: &Path) -> Vec<String> {
    let text = fs::read_to_string(repo.join(".worktreeinclude")).unwrap_or_default();
    text.lines().map(|l| l.trim().trim_end_matches('/').to_string()).filter(|l| !l.starts_with('#') && safe(l)).collect()
}

/// Thêm `/<đường dẫn>` vào `info/exclude` chung để symlink không hiện thành tệp mới
/// (mẫu `.ai/` trong `.gitignore` chỉ khớp thư mục, không khớp symlink).
fn exclude(git_dir: &Path, rels: &[String]) {
    let path = git_dir.join("info/exclude");
    let have = fs::read_to_string(&path).unwrap_or_default();
    let missing: Vec<String> = rels.iter().map(|r| format!("/{r}")).filter(|p| !have.lines().any(|l| l.trim() == p)).collect();
    if missing.is_empty() {
        return;
    }
    let _ = fs::create_dir_all(git_dir.join("info"));
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let head = if have.is_empty() || have.ends_with('\n') { "" } else { "\n" };
        let _ = write!(f, "{head}# Cascade worktree\n{}\n", missing.join("\n"));
    }
}

/// Trả danh sách đường dẫn đã nối.
pub fn link_shared(repo: &Path, worktree: &Path) -> Vec<String> {
    let mut wanted: Vec<String> = DEFAULTS.iter().map(|s| s.to_string()).collect();
    wanted.extend(include_list(repo));
    wanted.dedup();
    let mut linked = Vec::new();
    for rel in wanted {
        let (src, dst) = (repo.join(&rel), worktree.join(&rel));
        // Chỉ nối thứ git bỏ qua: tệp mới chưa commit thuộc về thư mục chính, không chia sẻ.
        let ignored = super::git::run(repo, &["check-ignore", "-q", &rel]).is_ok();
        if !ignored || fs::symlink_metadata(&src).is_err() || fs::symlink_metadata(&dst).is_ok() {
            continue;
        }
        if let Some(parent) = dst.parent() {
            let _ = fs::create_dir_all(parent);
        }
        #[cfg(unix)]
        let ok = std::os::unix::fs::symlink(&src, &dst).is_ok();
        #[cfg(windows)]
        let ok = if src.is_dir() {
            std::os::windows::fs::symlink_dir(&src, &dst).is_ok()
        } else {
            std::os::windows::fs::symlink_file(&src, &dst).is_ok()
        };
        if ok {
            linked.push(rel);
        }
    }
    exclude(&repo.join(".git"), &linked);
    linked
}
