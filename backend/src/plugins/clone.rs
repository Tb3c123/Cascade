//! Clone độc lập (không dùng `kit::git`): env sạch, HOME rỗng, không credential/hook/redirect, có hạn giờ.

use crate::error::AppError;
use crate::quota::reap;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

const LIMIT: Duration = Duration::from_secs(45);
#[cfg(unix)]
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
const FLAGS: [&str; 4] = ["credential.helper=", "http.followRedirects=false", "core.symlinks=false", "core.hooksPath=/dev/null"];

fn internal(e: std::io::Error) -> AppError { AppError::Internal(format!("Plugin git: {e}")) }

/// `protocol` luôn là `https` khi chạy thật; chỉ test trong crate dùng `file`.
fn git(home: &Path, protocol: &str) -> Command {
    let mut cmd = Command::new("git");
    cmd.env_clear();
    #[cfg(unix)]
    cmd.env("PATH", "/usr/bin:/bin");
    #[cfg(windows)]
    for k in ["PATH", "SystemRoot", "TEMP"] {
        if let Some(v) = std::env::var_os(k) { cmd.env(k, v); }
    }
    cmd.env("HOME", home).env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_ATTR_NOSYSTEM", "1").env("GIT_TERMINAL_PROMPT", "0").env("GIT_ALLOW_PROTOCOL", protocol)
        .env("GIT_LFS_SKIP_SMUDGE", "1");
    for f in FLAGS { cmd.args(["-c", f]); }
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
    #[cfg(unix)]
    // SAFETY: setrlimit an toàn giữa fork và exec.
    unsafe {
        cmd.pre_exec(|| {
            let lim = libc::rlimit { rlim_cur: MAX_FILE_BYTES as libc::rlim_t, rlim_max: MAX_FILE_BYTES as libc::rlim_t };
            libc::setrlimit(libc::RLIMIT_FSIZE, &lim);
            Ok(())
        });
    }
    cmd
}

async fn run(cmd: Command, what: &str) -> Result<Vec<u8>, AppError> {
    reap::capture(cmd, LIMIT).await.ok_or_else(|| AppError::BadRequest(format!("Không {what} được (repo không tồn tại, riêng tư, quá lớn hoặc quá hạn).")))
}

pub async fn shallow(url: &str, home: &Path, repo: &Path, protocol: &str) -> Result<(), AppError> {
    let mut cmd = git(home, protocol);
    cmd.args(["clone", "--depth", "1", "--no-checkout", "--no-recurse-submodules", "--template=", "--"]).arg(url).arg(repo);
    run(cmd, "clone").await.map(drop)
}

fn inside(home: &Path, repo: &Path, protocol: &str) -> Command {
    let mut cmd = git(home, protocol);
    cmd.arg("--git-dir").arg(repo.join(".git"));
    cmd
}

pub async fn head(home: &Path, repo: &Path, protocol: &str) -> Result<String, AppError> {
    let mut cmd = inside(home, repo, protocol);
    cmd.args(["rev-parse", "--verify", "HEAD"]);
    let sha = String::from_utf8_lossy(&run(cmd, "đọc commit").await?).trim().to_string();
    if sha.len() != 40 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(AppError::BadRequest("Repo không có commit SHA hợp lệ.".into()));
    }
    Ok(sha)
}

pub async fn ls_tree(home: &Path, repo: &Path, protocol: &str) -> Result<Vec<u8>, AppError> {
    let mut cmd = inside(home, repo, protocol);
    cmd.args(["ls-tree", "-r", "-l", "-z", "--full-tree", "HEAD"]);
    run(cmd, "đọc cây tệp").await
}

/// Nội dung thô của các blob (không qua filter hay đổi xuống dòng như `checkout`).
pub async fn blobs(home: &Path, repo: &Path, protocol: &str, oids: &[&str]) -> Result<Vec<u8>, AppError> {
    let list = home.join("oids");
    std::fs::write(&list, oids.iter().map(|o| format!("{o}\n")).collect::<String>()).map_err(internal)?;
    let mut cmd = inside(home, repo, protocol);
    cmd.args(["cat-file", "--batch"]).stdin(Stdio::from(std::fs::File::open(&list).map_err(internal)?));
    run(cmd, "lấy nội dung tệp").await
}
