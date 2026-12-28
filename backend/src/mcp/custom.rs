//! MCP tùy chỉnh (http hoặc stdio) người dùng tự thêm, lưu trong `mcp.json` mục `custom`; khóa mã hóa như preset.
//! `apply` dùng chung cho preset lẫn MCP tùy chỉnh (bật/tắt, CLI, khóa).

use super::{entry_of, fill, modify, presets, secret_of, Active, Entry, Key, CLIS};
use crate::auth::totp::encrypt_secret;
use crate::config::AppConfig;
use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Giá trị env gửi lên bằng dấu này nghĩa là giữ nguyên giá trị đã lưu (API không trả giá trị env).
pub const KEEP: &str = "•••";
const RESERVED: [&str; 4] = ["custom", "stitch", "cascade_context", "mcp-stitch"];

/// Phần định nghĩa do người dùng nhập (không gồm trạng thái bật và khóa).
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Def {
    pub id: String, pub name: String, pub kind: String, pub url: String, pub command: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub secret_header: Option<String>, pub secret_prefix: Option<String>, pub secret_env: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Custom {
    #[serde(flatten)]
    pub def: Def,
    #[serde(flatten)]
    pub entry: Entry,
}

impl Custom {
    pub fn id(&self) -> &str { &self.def.id }
    pub fn is_http(&self) -> bool { self.def.kind == "http" }
    pub fn key(&self) -> Option<Key> {
        let d = &self.def;
        if !self.is_http() { return d.secret_env.clone().map(Key::Env); }
        let name = d.secret_header.clone().unwrap_or_else(|| "Authorization".into());
        Some(Key::Header { name, prefix: d.secret_prefix.clone().unwrap_or_else(|| "Bearer ".into()) })
    }
    pub fn resolve(&self, cfg: &AppConfig) -> Active {
        let (d, http) = (&self.def, self.is_http());
        Active {
            id: d.id.clone(), name: d.name.clone(),
            command: if http { String::new() } else { d.command.clone() },
            url: if http { d.url.clone() } else { String::new() },
            args: d.args.iter().map(|a| fill(cfg, a)).collect(),
            env: d.env.iter().map(|(k, v)| (k.clone(), fill(cfg, v))).collect(),
            key: self.key(), secret: secret_of(cfg, &self.entry),
        }
    }
}

#[derive(Deserialize)]
pub struct CustomIn {
    #[serde(flatten)]
    pub def: Def,
    /// `true` khi bấm Thêm: báo lỗi nếu mã đã có thay vì ghi đè.
    #[serde(default)]
    pub create: bool,
    #[serde(flatten)]
    pub update: Update,
}

fn bad(msg: &str) -> AppError { AppError::BadRequest(msg.into()) }
fn env_name(s: &str) -> bool {
    (1..=64).contains(&s.len()) && !s.starts_with(|c: char| c.is_ascii_digit()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
fn clean(v: &Option<String>) -> Option<String> { v.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from) }
fn plain(s: &str, max: usize) -> bool { s.len() <= max && !s.chars().any(char::is_control) }

fn check(d: &mut Def) -> Result<(), AppError> {
    let slug = d.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
    if !(2..=32).contains(&d.id.len()) || !slug { return Err(bad("Mã chỉ gồm a-z, 0-9, _ hoặc -, dài 2–32 ký tự.")); }
    if presets::find(&d.id).is_some() || RESERVED.contains(&d.id.as_str()) { return Err(bad("Mã trùng MCP có sẵn.")); }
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

/// Tạo hoặc cập nhật một MCP tùy chỉnh; khóa và giá trị env `KEEP` được giữ từ bản cũ.
pub fn upsert(cfg: &AppConfig, inp: CustomIn) -> Result<(), AppError> {
    let CustomIn { mut def, create, update } = inp;
    def.id = def.id.trim().to_string();
    check(&mut def)?;
    modify(cfg, |s| {
        let old = s.custom.iter().position(|x| x.id() == def.id);
        if create && old.is_some() { return Err(bad("Mã này đã có.")); }
        let prev = old.map(|i| s.custom.remove(i));
        for (k, v) in def.env.iter_mut().filter(|(_, v)| v.as_str() == KEEP) {
            *v = prev.as_ref().and_then(|p| p.def.env.get(k).cloned()).unwrap_or_default();
        }
        let entry = prev.map_or_else(|| entry_of(s, &def.id), |p| p.entry);
        let mut c = Custom { def, entry };
        let takes = c.key().is_some();
        apply(cfg, &mut c.entry, update, takes)?;
        if let Some(i) = old { s.custom.insert(i, c) } else { s.custom.push(c) }
        Ok(())
    })
}

pub fn delete(cfg: &AppConfig, id: &str) -> Result<(), AppError> {
    modify(cfg, |s| {
        let n = s.custom.len();
        s.custom.retain(|c| c.id() != id);
        if s.custom.len() == n { return Err(AppError::NotFound(format!("Không có MCP {id}."))); }
        Ok(())
    })
}

#[derive(Deserialize, Default)]
pub struct Update {
    pub enabled: Option<bool>, pub clis: Option<Vec<String>>, pub secret: Option<String>,
    #[serde(default)]
    pub clear_secret: bool,
}

/// Áp bật/tắt, CLI, khóa vào một mục; `takes_key` = server này có chỗ nhận khóa.
pub fn apply(cfg: &AppConfig, e: &mut Entry, u: Update, takes_key: bool) -> Result<(), AppError> {
    if let Some(clis) = u.clis {
        if clis.iter().any(|c| !CLIS.contains(&c.as_str())) {
            return Err(AppError::BadRequest("CLI không hợp lệ.".into()));
        }
        e.clis = CLIS.iter().filter(|c| clis.iter().any(|x| x == *c)).map(|c| c.to_string()).collect();
    }
    if u.clear_secret { (e.secret, e.hint) = (None, None); }
    if let Some(raw) = u.secret.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
        if !takes_key || !(8..=500).contains(&raw.len()) || !raw.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(AppError::BadRequest("Khóa không đúng dạng.".into()));
        }
        e.secret = Some(hex::encode(encrypt_secret(&cfg.master_key, raw.as_bytes())?));
        e.hint = Some(format!("…{}", &raw[raw.len() - 4..]));
    }
    if let Some(on) = u.enabled { e.enabled = on; }
    Ok(())
}
