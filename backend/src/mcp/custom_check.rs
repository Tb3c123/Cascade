//! Kiểm tra định nghĩa MCP tùy chỉnh do người dùng nhập.

use super::custom::Def;
use super::presets;
use crate::error::AppError;

const RESERVED: [&str; 4] = ["custom", "stitch", "cascade_context", "mcp-stitch"];

pub(super) fn bad(msg: &str) -> AppError { AppError::BadRequest(msg.into()) }
fn env_name(s: &str) -> bool {
    (1..=64).contains(&s.len()) && !s.starts_with(|c: char| c.is_ascii_digit()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
fn clean(v: &Option<String>) -> Option<String> { v.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from) }
fn plain(s: &str, max: usize) -> bool { s.len() <= max && !s.chars().any(char::is_control) }

pub(super) fn check(d: &mut Def) -> Result<(), AppError> {
    let slug = d.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
    if !(2..=32).contains(&d.id.len()) || !slug { return Err(bad("Mã chỉ gồm a-z, 0-9, _ hoặc -, dài 2–32 ký tự.")); }
    if presets::find(&d.id).is_some() || RESERVED.contains(&d.id.as_str()) { return Err(bad("Mã trùng MCP có sẵn.")); }
    if d.id.starts_with("plg-") { return Err(bad("Tiền tố 'plg-' dành riêng cho MCP của plugin.")); }
    d.name = d.name.trim().chars().take(60).collect();
    if d.name.is_empty() { d.name = d.id.clone(); }
    let word = |s: &str| !s.is_empty() && plain(s, 500) && !s.contains(char::is_whitespace);
    let ok = match d.kind.as_str() {
        "http" => word(&d.url) && (d.url.starts_with("https://") || d.url.starts_with("http://")),
        "stdio" => word(&d.command),
        _ => return Err(bad("Kiểu phải là http hoặc stdio.")),
    };
    if !ok { return Err(bad(if d.kind == "http" { "URL phải bắt đầu bằng http:// hoặc https://." } else { "Lệnh không hợp lệ." })); }
    if d.args.len() > 50 || !d.args.iter().all(|a| plain(a, 500)) { return Err(bad("Tham số không hợp lệ.")); }
    if d.env.len() > 30 || !d.env.iter().all(|(k, v)| env_name(k) && plain(v, 2000)) { return Err(bad("Biến env không hợp lệ.")); }
    (d.secret_header, d.secret_env) = (clean(&d.secret_header), clean(&d.secret_env));
    let header_ok = d.secret_header.as_deref().is_none_or(|h| h.len() <= 64 && h.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
    if !header_ok || !d.secret_prefix.as_deref().is_none_or(|p| plain(p, 40)) { return Err(bad("Header hoặc tiền tố không hợp lệ.")); }
    if !d.secret_env.as_deref().is_none_or(env_name) { return Err(bad("Tên biến env của khóa không hợp lệ.")); }
    Ok(())
}
