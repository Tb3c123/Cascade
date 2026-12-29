//! Kiểm tra địa chỉ kho và chạy git cho việc clone. Không bao giờ trả stderr thô ra ngoài.
use crate::config::AppConfig;
use crate::quota::reap::{kill_and_reap, own_group};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::sync::Notify;

const LIMIT: Duration = Duration::from_secs(180);

#[derive(Clone, Debug)]
pub struct RepoUrl { pub url: String, host: String, port: u16 }

fn internal_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_multicast() || a == 0 || a >= 240
        || (a == 100 && (64..128).contains(&b)) || (a == 192 && b == 0 && c == 0) || (a == 198 && (b & 0xfe) == 18)
}

fn internal_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    let v4 = |hi: u16, lo: u16| internal_v4(Ipv4Addr::from((u32::from(hi) << 16) | u32::from(lo)));
    ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() || (s[0] & 0xfe00) == 0xfc00 || (s[0] & 0xff80) == 0xfe80
        || ((s[..5] == [0; 5] || s[..6] == [0x64, 0xff9b, 0, 0, 0, 0]) && v4(s[6], s[7])) || (s[0] == 0x2002 && v4(s[1], s[2]))
}

fn internal(ip: IpAddr) -> bool { match ip { IpAddr::V4(v) => internal_v4(v), IpAddr::V6(v) => internal_v6(v) } }

/// Chỉ `https://` tới máy công khai, không kèm tài khoản, query hay fragment.
pub fn check_url(raw: &str) -> Option<RepoUrl> {
    let url = raw.trim();
    let bad = |c: char| c.is_whitespace() || c.is_control() || "\"'`\\?#".contains(c);
    let rest = url.strip_prefix("https://").filter(|_| url.len() <= 500 && !url.contains(bad))?;
    let (authority, path) = rest.split_once('/')?;
    let (host, port) = match authority.strip_prefix('[') {
        Some(v6) => v6.split_once(']').map(|(h, p)| (h, p.strip_prefix(':').or(p.is_empty().then_some(""))))?,
        None => authority.split_once(':').map_or((authority, Some("")), |(h, p)| (h, Some(p))),
    };
    let port = match port? { "" => 443, p => p.parse::<u16>().ok()? };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let public = match host.parse::<IpAddr>() {
        Ok(ip) => !internal(ip),
        Err(_) => {
            // Tên máy phải có đuôi chữ: chặn các dạng số như `127.1`, `0x7f.0.0.1`, `2130706433`.
            let tld = host.rsplit_once('.').map_or("", |(_, t)| t);
            tld.chars().any(|c| c.is_ascii_alphabetic()) && !tld.starts_with("0x")
                && !["localhost", "local", "internal", "lan", "arpa"].contains(&tld)
                && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        }
    };
    (public && !path.is_empty()).then(|| RepoUrl { url: url.to_string(), host, port })
}

/// Phân giải rồi chặn địa chỉ nội bộ; trả cấu hình ghim IP để tên không đổi địa chỉ giữa chừng.
async fn pin(repo: &RepoUrl) -> Result<Option<String>, String> {
    if repo.host.parse::<IpAddr>().is_ok() { return Ok(None); }
    let looked = tokio::time::timeout(Duration::from_secs(10), tokio::net::lookup_host((repo.host.as_str(), repo.port))).await;
    let ips: Vec<IpAddr> = looked.ok().and_then(Result::ok).ok_or("Không phân giải được tên máy chứa kho.")?.map(|a| a.ip()).collect();
    if ips.is_empty() || ips.iter().any(|ip| internal(*ip)) {
        return Err("Địa chỉ kho trỏ vào mạng nội bộ nên bị chặn.".into());
    }
    let list: Vec<String> = ips.iter().map(|ip| if ip.is_ipv6() { format!("[{ip}]") } else { ip.to_string() }).collect();
    Ok(Some(format!("http.curloptResolve={}:{}:{}", repo.host, repo.port, list.join(","))))
}

fn command(cfg: &AppConfig, use_login: bool) -> Command {
    let mut cmd = Command::new("git");
    if use_login {
        let shared = cfg.shared_dir.join("git/gitconfig");
        let own = std::env::var("HOME").is_ok_and(|h| Path::new(&h).join(".gitconfig").exists());
        if !own && std::env::var_os("GIT_CONFIG_GLOBAL").is_none() && shared.is_file() {
            cmd.env("GIT_CONFIG_GLOBAL", shared);
        }
        cmd.env_remove("GIT_ASKPASS").env_remove("SSH_ASKPASS");
    } else {
        // HOME giả để libcurl không đọc `~/.netrc` của người dùng.
        cmd.env_clear().env("HOME", "/nonexistent").env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_NOSYSTEM", "1");
        for key in ["PATH", "SystemRoot", "HTTPS_PROXY", "https_proxy", "NO_PROXY", "no_proxy", "SSL_CERT_FILE", "SSL_CERT_DIR"] {
            if let Some(v) = std::env::var_os(key) { cmd.env(key, v); }
        }
        cmd.args(["-c", "credential.helper="]);
    }
    cmd.env("GIT_TERMINAL_PROMPT", "0").env("GIT_ALLOW_PROTOCOL", "https").env("LC_ALL", "C");
    cmd.args(["-c", "http.followRedirects=false"]);
    cmd
}

/// Nhánh git tùy chọn: rỗng thì dùng nhánh mặc định của kho; chặn cờ (`-…`) và ký tự điều khiển.
pub fn check_branch(raw: &str) -> Result<Option<String>, &'static str> {
    let b = raw.trim();
    if b.is_empty() { return Ok(None); }
    let bad = |c: char| c.is_whitespace() || c.is_control() || "~^:?*[\\".contains(c);
    if b.len() > 128 || b.starts_with('-') || b.starts_with('/') || b.ends_with('/') || b.ends_with('.')
        || b.ends_with(".lock") || b.contains("..") || b.contains("@{") || b.contains("//") || b.contains(bad) {
        return Err("Tên nhánh không hợp lệ.");
    }
    Ok(Some(b.to_string()))
}

/// Clone vào `dest`; hủy hoặc quá hạn thì dừng cả nhóm tiến trình. `Ok(false)` = đã hủy.
pub async fn clone(cfg: &AppConfig, repo: &RepoUrl, dest: &Path, branch: Option<&str>, use_login: bool, cancel: &Notify) -> Result<bool, String> {
    let resolved = tokio::select! { r = pin(repo) => r?, _ = cancel.notified() => return Ok(false) };
    let mut cmd = command(cfg, use_login);
    if let Some(conf) = resolved { cmd.args(["-c", &conf]); }
    cmd.args(["clone", "--quiet"]);
    if let Some(b) = branch { cmd.args(["--branch", b]); }
    cmd.arg("--").arg(&repo.url).arg(dest);
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).kill_on_drop(true);
    own_group(&mut cmd);
    let mut child = cmd.spawn().map_err(|_| "Không chạy được git.".to_string())?;
    let mut pipe = child.stderr.take();
    let run = async {
        let mut err = Vec::new();
        if let Some(p) = pipe.as_mut() { let _ = p.read_to_end(&mut err).await; }
        (child.wait().await, err)
    };
    let done = tokio::select! {
        r = run => Some(r),
        _ = cancel.notified() => None,
        _ = tokio::time::sleep(LIMIT) => Some((Err(std::io::ErrorKind::TimedOut.into()), Vec::new())),
    };
    match done {
        Some((Ok(status), _)) if status.success() => Ok(true),
        Some((Ok(_), err)) => Err(explain(&String::from_utf8_lossy(&err))),
        Some((Err(_), _)) => { kill_and_reap(&mut child).await; Err(format!("Clone quá {} giây nên đã dừng.", LIMIT.as_secs())) }
        None => { kill_and_reap(&mut child).await; Ok(false) }
    }
}

fn explain(stderr: &str) -> String {
    let has = |s: &str| stderr.contains(s);
    if has("Authentication failed") || has("could not read Username") || has("terminal prompts disabled") {
        "Kho cần đăng nhập hoặc đăng nhập không đúng. Với kho riêng, hãy bật “Dùng đăng nhập Git của máy này”."
    } else if has("returned error: 30") || has("redirect") {
        "Địa chỉ kho chuyển hướng nên bị chặn. Hãy dùng địa chỉ cuối cùng của kho."
    } else if has("Remote branch") && has("not found") {
        "Không tìm thấy nhánh yêu cầu trong kho."
    } else if has("not found") {
        "Không tìm thấy kho ở địa chỉ này."
    } else { "git clone thất bại. Hãy kiểm tra địa chỉ kho và kết nối mạng." }
    .to_string()
}
