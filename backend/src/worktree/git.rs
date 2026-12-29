//! Lệnh git dùng chung và tên nhánh cho worktree.
use std::path::{Path, PathBuf};
use std::process::Command;

/// Chạy git trong `dir`; trả stdout đã cắt khoảng trắng, lỗi thì trả stderr.
pub fn run(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git").arg("-C").arg(dir).args(["-c", "core.quotepath=off"]).args(args).output()
        .map_err(|e| format!("không chạy được git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Fetch `branch` từ `origin` (không hỏi mật khẩu; lỗi mạng thì dùng ref đã có). Trả ref nếu tồn tại.
pub fn remote_start(dir: &Path, branch: &str) -> Option<String> {
    let full = format!("refs/remotes/origin/{branch}");
    let spec = format!("+refs/heads/{branch}:{full}");
    let _ = Command::new("git").arg("-C").arg(dir).env("GIT_TERMINAL_PROMPT", "0")
        .args(["-c", "http.lowSpeedLimit=1000", "-c", "http.lowSpeedTime=15", "fetch", "--quiet", "--no-tags", "origin", &spec])
        .output();
    run(dir, &["rev-parse", "--verify", "-q", &full]).ok().map(|_| full)
}

/// Thư mục `.git` thật của kho: với worktree, `.git` là tệp `gitdir: <kho>/.git/worktrees/<tên>`.
pub fn git_dir(cwd: &Path) -> Option<PathBuf> {
    let dot = cwd.join(".git");
    if dot.is_file() {
        let text = std::fs::read_to_string(&dot).ok()?;
        let gitdir = PathBuf::from(text.trim().strip_prefix("gitdir:")?.trim());
        return gitdir.ancestors().find(|d| d.file_name().is_some_and(|n| n == ".git")).map(Path::to_path_buf);
    }
    cwd.ancestors().map(|d| d.join(".git")).find(|d| d.is_dir())
}

/// Thư mục `.ai/` của kho chính khi `cwd` là worktree, để CLI ghi báo cáo về một chỗ.
pub fn main_ai_dir(cwd: &Path) -> Option<String> {
    if !cwd.join(".git").is_file() {
        return None;
    }
    let ai = git_dir(cwd)?.parent()?.join(".ai");
    ai.is_dir().then(|| ai.to_string_lossy().into_owned())
}

fn fold(c: char) -> char {
    const GROUPS: [(&str, char); 7] = [
        ("àáạảãâầấậẩẫăằắặẳẵ", 'a'), ("èéẹẻẽêềếệểễ", 'e'), ("ìíịỉĩ", 'i'), ("òóọỏõôồốộổỗơờớợởỡ", 'o'),
        ("ùúụủũưừứựửữ", 'u'), ("ỳýỵỷỹ", 'y'), ("đ", 'd'),
    ];
    let lower = c.to_lowercase().next().unwrap_or(c);
    GROUPS.iter().find(|(set, _)| set.contains(lower)).map(|(_, a)| *a).unwrap_or(lower)
}

/// `cascade/<tên chat không dấu>-<6 ký tự cuối mã thread>`, chỉ gồm a-z, 0-9 và `-`.
pub fn branch_name(title: &str, thread_id: &str) -> String {
    let mut slug = String::new();
    for c in title.chars().map(fold) {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
        if slug.len() >= 32 {
            break;
        }
    }
    let slug = slug.trim_matches('-');
    let tail: String = thread_id.chars().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect();
    format!("cascade/{}-{tail}", if slug.is_empty() { "chat" } else { slug })
}
