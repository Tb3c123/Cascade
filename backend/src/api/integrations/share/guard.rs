//! Chống DDoS cho `/r/:token`: giới hạn theo IP + theo từng link + cache RAM LRU.
use axum::http::HeaderMap;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};

const IP_LIMIT_PER_MIN: u32 = 20;
const SHARE_LIMIT_PER_MIN: u32 = 300;
const CACHE_CAP: usize = 16;

#[derive(Clone)]
pub struct CachedShare {
    pub id: String,
    pub expires_at: i64,
    pub etag: String,
    pub body: Arc<Vec<u8>>,
}

struct Window {
    started_at: i64,
    count: u32,
}

#[derive(Default)]
struct GuardState {
    ips: HashMap<String, Window>,
    shares: HashMap<String, Window>,
    cache: HashMap<String, CachedShare>,
    order: VecDeque<String>,
}

fn state() -> &'static Mutex<GuardState> {
    static GUARD: OnceLock<Mutex<GuardState>> = OnceLock::new();
    GUARD.get_or_init(|| Mutex::new(GuardState::default()))
}

pub fn client_ip(headers: &HeaderMap) -> String {
    if let Some(ip) = headers.get("cf-connecting-ip").and_then(|v| v.to_str().ok()).map(str::trim).filter(|s| !s.is_empty()) {
        return ip.to_string();
    }
    if let Some(ip) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()).and_then(|s| s.split(',').next()).map(str::trim).filter(|s| !s.is_empty()) {
        return ip.to_string();
    }
    "local".into()
}

fn hit(map: &mut HashMap<String, Window>, key: &str, now: i64, limit: u32) -> bool {
    if map.len() > 2000 {
        map.retain(|_, w| now - w.started_at < 60);
    }
    let w = map.entry(key.to_string()).or_insert(Window { started_at: now, count: 0 });
    if now - w.started_at >= 60 {
        w.started_at = now;
        w.count = 0;
    }
    w.count += 1;
    w.count <= limit
}

pub fn allow_ip(ip: &str, now: i64) -> bool {
    let Ok(mut g) = state().lock() else { return true; };
    hit(&mut g.ips, ip, now, IP_LIMIT_PER_MIN)
}

pub fn allow_share(share_key: &str, now: i64) -> bool {
    let Ok(mut g) = state().lock() else { return true; };
    hit(&mut g.shares, share_key, now, SHARE_LIMIT_PER_MIN)
}

pub fn get_cached(token_hash: &str, now: i64) -> Option<CachedShare> {
    let Ok(mut g) = state().lock() else { return None; };
    let item = g.cache.get(token_hash).cloned()?;
    if item.expires_at <= now {
        g.cache.remove(token_hash);
        return None;
    }
    Some(item)
}

pub fn put_cached(token_hash: String, entry: CachedShare) {
    let Ok(mut g) = state().lock() else { return; };
    if !g.cache.contains_key(&token_hash) {
        while g.order.len() >= CACHE_CAP {
            if let Some(old) = g.order.pop_front() {
                g.cache.remove(&old);
            }
        }
        g.order.push_back(token_hash.clone());
    }
    g.cache.insert(token_hash, entry);
}

pub fn evict_all() {
    let Ok(mut g) = state().lock() else { return; };
    g.cache.clear();
    g.order.clear();
}

pub fn evict_id(id: &str) {
    let Ok(mut g) = state().lock() else { return; };
    g.cache.retain(|_, v| v.id != id);
}
