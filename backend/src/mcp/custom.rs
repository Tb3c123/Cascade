//! MCP tùy chỉnh (http hoặc stdio) người dùng tự thêm, lưu trong `mcp.json` mục `custom`; khóa mã hóa như preset.
//! Giá trị env mã hóa (xem `env_enc`).

use super::custom_check::{bad, check};
use super::{apply, entry_of, env_enc, fill, modify, secret_of, Active, Entry, Key, Stored, Update};
use crate::config::AppConfig;
use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Giá trị env gửi lên bằng dấu này nghĩa là giữ nguyên giá trị đã lưu (API không trả giá trị env).
pub const KEEP: &str = "•••";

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
    /// Chỗ giải mã env duy nhất; lỗi thì không trả `Active` để server không bị gắn hay chạy thử.
    pub fn resolve(&self, cfg: &AppConfig) -> Result<Active, AppError> {
        let (d, http) = (&self.def, self.is_http());
        let env = env_enc::open_all(cfg, &d.env)
            .ok_or_else(|| AppError::Conflict(format!("Không giải mã được env của MCP {}. Hãy nhập lại giá trị env.", d.name)))?;
        Ok(Active {
            id: d.id.clone(), name: d.name.clone(),
            command: if http { String::new() } else { d.command.clone() },
            url: if http { d.url.clone() } else { String::new() },
            args: d.args.iter().map(|a| fill(cfg, a)).collect(),
            static_env: vec![],
            headers: vec![],
            env: env.into_iter().map(|(k, v)| (k, fill(cfg, &v))).collect(),
            key: self.key(), secret: secret_of(cfg, &self.entry),
        })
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

/// Tạo hoặc cập nhật một MCP tùy chỉnh; khóa và giá trị env `KEEP` được giữ từ bản cũ.
pub fn upsert(cfg: &AppConfig, inp: CustomIn) -> Result<(), AppError> {
    modify(cfg, |s| upsert_in(cfg, s, inp))
}

/// Phần sửa trong bộ nhớ, dùng khi đã giữ khóa `mcp.json` (không gọi `modify` bên trong). Lỗi thì `s` giữ nguyên.
pub fn upsert_in(cfg: &AppConfig, s: &mut Stored, inp: CustomIn) -> Result<(), AppError> {
    let CustomIn { mut def, create, update } = inp;
    def.id = def.id.trim().to_string();
    check(&mut def)?;
    let old = s.custom.iter().position(|x| x.id() == def.id);
    if create && old.is_some() { return Err(bad("Mã này đã có.")); }
    let prev = old.map(|i| &s.custom[i]);
    for (k, v) in def.env.iter_mut() {
        *v = if v == KEEP {
            prev.and_then(|p| p.def.env.get(k).cloned())
                .ok_or_else(|| AppError::BadRequest(format!("Biến env {k} chưa có giá trị đã lưu. Hãy nhập lại giá trị.")))?
        } else {
            env_enc::seal(cfg, v)?
        };
    }
    let entry = prev.map_or_else(|| entry_of(s, &def.id), |p| p.entry.clone());
    let mut c = Custom { def, entry };
    let takes = c.key().is_some();
    apply(cfg, &mut c.entry, update, takes)?;
    match old {
        Some(i) => s.custom[i] = c,
        None => s.custom.push(c),
    }
    Ok(())
}

pub fn delete(cfg: &AppConfig, id: &str) -> Result<(), AppError> {
    modify(cfg, |s| {
        let n = s.custom.len();
        s.custom.retain(|c| c.id() != id);
        if s.custom.len() == n { return Err(AppError::NotFound(format!("Không có MCP {id}."))); }
        super::project::drop_server(s, id);
        Ok(())
    })
}
