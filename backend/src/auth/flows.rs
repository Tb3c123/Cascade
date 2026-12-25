//! Trạng thái ngắn hạn của Passkey và OAuth, chỉ nằm trong RAM.
//!
//! Challenge/state là token tự ký (nonce + hạn + HMAC) nên các endpoint công khai không phải
//! cấp phát bộ nhớ. Khóa ký sinh mới mỗi lần khởi động; token đã dùng được nhớ tới khi hết hạn.

use crate::auth::{random_bytes, random_hex, unix_now};
use crate::error::AppError;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

pub const FLOW_TTL: i64 = 600;
const MAX_DEVICES: usize = 32;

#[derive(Clone, Debug)]
pub struct DeviceFlow {
    pub device_code: String,
    pub client_id: String,
    /// `Some(token_hash)`: đang liên kết trong đúng phiên này. `None`: khôi phục.
    pub link_session: Option<String>,
    pub expires_at: i64,
    pub interval: i64,
    pub next_poll: i64,
}

pub struct AuthFlows {
    key: [u8; 32],
    used: Mutex<HashMap<String, i64>>,
    devices: Mutex<HashMap<String, DeviceFlow>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Default for AuthFlows {
    fn default() -> Self {
        Self::new()
    }
}

impl AuthFlows {
    /// Dừng hẳn nếu hệ điều hành không cấp được số ngẫu nhiên: không được ký bằng khóa đoán được.
    pub fn new() -> Self {
        let key = random_bytes::<32>().expect("OS RNG");
        Self { key, used: Mutex::default(), devices: Mutex::default() }
    }

    fn mac(&self, purpose: &str, head: &[u8]) -> Hmac<Sha256> {
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.key).expect("HMAC accepts any key length");
        mac.update(head);
        mac.update(purpose.as_bytes());
        mac
    }

    /// Token base64url gắn với `purpose`, dùng được một lần trong `FLOW_TTL` giây.
    pub fn issue(&self, purpose: &str) -> Result<String, AppError> {
        let mut raw = random_bytes::<16>()?.to_vec();
        raw.extend_from_slice(&(unix_now() + FLOW_TTL).to_be_bytes());
        let tag = self.mac(purpose, &raw).finalize().into_bytes();
        raw.extend_from_slice(&tag);
        Ok(URL_SAFE_NO_PAD.encode(raw))
    }

    pub fn consume(&self, purpose: &str, token: &str) -> bool {
        let Ok(raw) = URL_SAFE_NO_PAD.decode(token) else { return false };
        if raw.len() != 56 {
            return false;
        }
        let (head, tag) = raw.split_at(24);
        if self.mac(purpose, head).verify_slice(tag).is_err() {
            return false;
        }
        let expires = i64::from_be_bytes(head[16..].try_into().unwrap_or_default());
        let now = unix_now();
        if expires <= now {
            return false;
        }
        let mut used = lock(&self.used);
        used.retain(|_, exp| *exp > now);
        used.insert(token.to_string(), expires).is_none()
    }

    /// Chặn sớm trước khi gọi ra GitHub; `add_device` vẫn kiểm tra lại.
    pub fn has_device_room(&self) -> bool {
        let mut map = lock(&self.devices);
        map.retain(|_, f| f.expires_at > unix_now());
        map.len() < MAX_DEVICES
    }

    pub fn add_device(&self, flow: DeviceFlow) -> Result<String, AppError> {
        let id = random_hex::<16>()?;
        let mut map = lock(&self.devices);
        if map.len() >= MAX_DEVICES {
            return Err(AppError::TooManyRequests { retry_after: 60, message: "Đang có quá nhiều yêu cầu GitHub. Thử lại sau.".into() });
        }
        map.insert(id.clone(), flow);
        Ok(id)
    }

    /// Trả `(flow, true)` nếu đã tới lượt hỏi GitHub; đồng thời dời mốc để hai lượt poll không chạy chồng nhau.
    pub fn poll_device(&self, id: &str) -> Option<(DeviceFlow, bool)> {
        let now = unix_now();
        let mut map = lock(&self.devices);
        map.retain(|_, f| f.expires_at > now);
        let flow = map.get_mut(id)?;
        let due = now >= flow.next_poll;
        if due {
            flow.next_poll = now + flow.interval;
        }
        Some((flow.clone(), due))
    }

    pub fn slow_down(&self, id: &str, interval: i64) {
        if let Some(f) = lock(&self.devices).get_mut(id) {
            f.interval = interval;
            f.next_poll = unix_now() + interval;
        }
    }

    pub fn remove_device(&self, id: &str) -> bool {
        lock(&self.devices).remove(id).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_is_single_use_and_bound_to_purpose_and_instance() {
        let f = AuthFlows::new();
        let t = f.issue("a").unwrap();
        assert!(!f.consume("b", &t) && !AuthFlows::new().consume("a", &t));
        assert!(f.consume("a", &t));
        assert!(!f.consume("a", &t) && !f.consume("a", "rác"));
    }
}
