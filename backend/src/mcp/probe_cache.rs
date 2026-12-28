//! Kết quả chạy thử gần nhất, chỉ giữ trong bộ nhớ. Gắn với băm cấu hình nên sửa MCP là kết quả cũ tự vô hiệu.
//! Không lưu chuỗi lỗi.

use super::{Active, Key};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// Quá mức này codex bỏ server lúc khởi động (`startup_timeout_sec`).
const SLOW_CODEX_MS: u64 = 60_000;

#[derive(Serialize, Clone, Debug)]
pub struct ProbeBadge {
    pub ok: bool,
    pub tools: Vec<String>,
    pub duration_ms: u64,
    pub tested_at: u64,
    pub slow_codex: bool,
}

impl ProbeBadge {
    pub fn new(ok: bool, tools: Vec<String>, duration_ms: u64) -> Self {
        let tested_at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        Self { ok, tools, duration_ms, tested_at, slow_codex: duration_ms > SLOW_CODEX_MS }
    }
}

struct CachedProbe { config_hash: String, badge: ProbeBadge }

fn cache() -> MutexGuard<'static, HashMap<String, CachedProbe>> {
    static CACHE: OnceLock<Mutex<HashMap<String, CachedProbe>>> = OnceLock::new();
    CACHE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

fn config_hash(a: &Active) -> String {
    let key = a.key.as_ref().map(|k| match k {
        Key::Env(n) => vec![n.clone()],
        Key::Header { name, prefix } => vec![name.clone(), prefix.clone()],
    });
    let raw = serde_json::json!([a.command, a.args, a.url, a.static_env, a.env, key, a.secret,
        a.headers.iter().map(|h| (&h.name, &h.value)).collect::<Vec<_>>()]).to_string();
    hex::encode(Sha256::digest(raw.as_bytes()))
}

pub fn put(a: &Active, badge: ProbeBadge) {
    cache().insert(a.id.clone(), CachedProbe { config_hash: config_hash(a), badge });
}

pub fn get(a: &Active) -> Option<ProbeBadge> {
    cache().get(&a.id).filter(|c| c.config_hash == config_hash(a)).map(|c| c.badge.clone())
}
