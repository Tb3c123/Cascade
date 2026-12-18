//! Nguồn kiến thức: repo git chứa kit (luật, skill, mẫu, tool), mặc định là HomeNas.
//! Chỉ đọc trạng thái ở đây; cập nhật và commit nằm ở `actions`.

pub mod actions;
pub mod library;
pub mod projects;

use crate::config::AppConfig;
use crate::error::AppError;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Change { pub status: String, pub path: String }

#[derive(Debug, Default, Serialize)]
pub struct KitStatus {
    pub kit_dir: String,
    pub repo_dir: String,
    /// Đường dẫn kit tính từ gốc repo, rỗng nếu kit chính là gốc repo.
    pub kit_prefix: String,
    pub remote: String,
    pub branch: String,
    pub head: String,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub incoming_commits: Vec<String>,
    pub incoming_files: Vec<Change>,
    pub local_changes: Vec<Change>,
    pub fetch_error: Option<String>,
}

/// Chạy git không hỏi mật khẩu, có giới hạn thời gian; lỗi trả về dòng cuối của stderr.
pub(crate) async fn git(config: &AppConfig, dir: &Path, args: &[&str], secs: u64) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.args(["-c", "core.quotepath=false", "-C"]).arg(dir).args(args).env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null()).kill_on_drop(true);
    // Giống runner: container tạo lại thì mất ~/.gitconfig, nên dùng cấu hình chung để có tên và đăng nhập.
    let shared_cfg = config.shared_dir.join("git/gitconfig");
    let own = std::env::var("HOME").is_ok_and(|h| Path::new(&h).join(".gitconfig").exists());
    if !own && std::env::var_os("GIT_CONFIG_GLOBAL").is_none() && shared_cfg.is_file() {
        cmd.env("GIT_CONFIG_GLOBAL", shared_cfg);
    }
    let out = tokio::time::timeout(Duration::from_secs(secs), cmd.output()).await
        .map_err(|_| format!("git {} chạy quá {secs} giây.", args[0]))?
        .map_err(|e| format!("Không chạy được git: {e}"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let msg = err.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    Err(msg.chars().take(400).collect())
}

/// Bỏ phần đăng nhập trong URL remote trước khi trả cho giao diện.
fn public_url(url: &str) -> String {
    match (url.find("://"), url.rfind('@')) {
        (Some(s), Some(at)) if at > s => format!("{}{}", &url[..s + 3], &url[at + 1..]),
        _ => url.to_string(),
    }
}

/// `git status --porcelain` và `git diff --name-status` về cùng một dạng.
pub(crate) fn parse_changes(text: &str, porcelain: bool) -> Vec<Change> {
    text.lines().filter(|l| l.len() > 2).map(|l| {
        let (status, rest) = if porcelain { (l[..2].trim(), &l[3..]) } else { l.split_once('\t').unwrap_or((l, "")) };
        let path = rest.rsplit(['\t']).next().unwrap_or(rest);
        let path = path.rsplit(" -> ").next().unwrap_or(path).trim_matches('"');
        Change { status: status.chars().take(2).collect(), path: path.to_string() }
    }).collect()
}

pub(crate) fn in_kit(prefix: &str, path: &str) -> bool {
    prefix.is_empty() || path.strip_prefix(prefix).is_some_and(|r| r.starts_with('/'))
}

async fn locate(config: &AppConfig) -> Result<(PathBuf, String), AppError> {
    let kit = std::fs::canonicalize(&config.shared_dir)
        .map_err(|_| AppError::NotFound(format!("Không thấy thư mục kit {}.", config.shared_dir.display())))?;
    let top = git(config, &kit, &["rev-parse", "--show-toplevel"], 10).await
        .map_err(|_| AppError::NotFound("Thư mục kit chưa là repo git. Chạy git init trong thư mục kit, hoặc xoá nó rồi đặt CASCADE_KIT_REPO và khởi động lại Cascade.".into()))?;
    let repo = std::fs::canonicalize(&top).unwrap_or_else(|_| PathBuf::from(&top));
    let prefix = kit.strip_prefix(&repo).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    Ok((repo, prefix))
}

pub async fn status(config: &AppConfig, fetch: bool) -> Result<KitStatus, AppError> {
    let (repo, prefix) = locate(config).await?;
    let run = |args: &'static [&'static str], secs| { let repo = repo.clone(); async move { git(config, &repo, args, secs).await } };
    let mut s = KitStatus {
        kit_dir: config.shared_dir.to_string_lossy().into_owned(),
        repo_dir: repo.to_string_lossy().into_owned(),
        kit_prefix: prefix,
        remote: public_url(&run(&["remote", "get-url", "origin"], 10).await.unwrap_or_default()),
        branch: run(&["rev-parse", "--abbrev-ref", "HEAD"], 10).await.unwrap_or_default(),
        head: run(&["rev-parse", "--short", "HEAD"], 10).await.unwrap_or_default(),
        ..Default::default()
    };
    if fetch && !s.remote.is_empty() {
        s.fetch_error = run(&["fetch", "--quiet", "origin"], 60).await.err();
    }
    s.upstream = run(&["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"], 10).await.ok();
    if s.upstream.is_some() {
        let counts = run(&["rev-list", "--left-right", "--count", "HEAD...@{u}"], 10).await.unwrap_or_default();
        let mut n = counts.split_whitespace().map(|v| v.parse::<u32>().unwrap_or(0));
        (s.ahead, s.behind) = (n.next().unwrap_or(0), n.next().unwrap_or(0));
        let log = run(&["log", "--format=%h %s", "-n", "30", "HEAD..@{u}"], 10).await.unwrap_or_default();
        s.incoming_commits = log.lines().map(str::to_string).collect();
        let diff = run(&["diff", "--name-status", "HEAD...@{u}"], 20).await.unwrap_or_default();
        s.incoming_files = parse_changes(&diff, false);
    }
    let local = run(&["status", "--porcelain=v1", "--untracked-files=all"], 20).await.unwrap_or_default();
    s.local_changes = parse_changes(&local, true);
    Ok(s)
}
