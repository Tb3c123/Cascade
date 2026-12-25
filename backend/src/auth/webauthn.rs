//! Kiểm tra WebAuthn ES256: clientDataJSON, authenticatorData và chữ ký ECDSA P-256.

use crate::auth::flows::AuthFlows;
use axum::http::{header, HeaderMap};
use base64::engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD};
use base64::Engine;
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature, VerifyingKey};
use p256::pkcs8::DecodePublicKey;
use serde::Deserialize;
use sha2::{Digest, Sha256};

const FLAG_USER_PRESENT: u8 = 0x01;
const AUTH_DATA_MIN: usize = 37;

#[derive(Deserialize)]
struct ClientData {
    #[serde(rename = "type")]
    kind: String,
    challenge: String,
    origin: String,
}

/// Tên máy chủ mà trình duyệt đang mở (kèm cổng nếu có), giống cách `check_origin` so sánh.
pub fn request_host(headers: &HeaderMap) -> String {
    headers.get(header::HOST).and_then(|v| v.to_str().ok()).filter(|h| !h.is_empty()).unwrap_or("localhost").to_ascii_lowercase()
}

/// RP ID là tên miền không kèm cổng.
pub fn rp_id(host: &str) -> &str {
    match host.rfind(':') {
        Some(i) if !host.ends_with(']') => &host[..i],
        _ => host,
    }
}

/// Nhận cả base64 thường lẫn base64url, có hoặc không có dấu `=`.
pub fn decode_b64(input: &str) -> Option<Vec<u8>> {
    let clean = input.trim().trim_end_matches('=').replace('-', "+").replace('_', "/");
    STANDARD_NO_PAD.decode(clean).ok()
}

/// Đưa credential id về base64url không đệm để tra cứu ổn định.
pub fn normalize_cred_id(input: &str) -> Option<String> {
    let raw = decode_b64(input)?;
    (1..=1023).contains(&raw.len()).then(|| URL_SAFE_NO_PAD.encode(raw))
}

/// Đúng loại thao tác, đúng origin và challenge do chính máy chủ cấp, chưa dùng.
pub fn check_client_data(flows: &AuthFlows, raw: &[u8], kind: &str, purpose: &str, host: &str) -> Result<(), &'static str> {
    let data: ClientData = serde_json::from_slice(raw).map_err(|_| "clientDataJSON không hợp lệ.")?;
    if data.kind != kind {
        return Err("Sai loại thao tác WebAuthn.");
    }
    let origin_host = data.origin.split("://").nth(1).unwrap_or("");
    if !origin_host.eq_ignore_ascii_case(host) {
        return Err("Origin của Passkey không khớp với máy chủ.");
    }
    if !flows.consume(purpose, data.challenge.trim_end_matches('=')) {
        return Err("Challenge không hợp lệ, đã dùng hoặc hết hạn.");
    }
    Ok(())
}

pub fn is_valid_public_key(spki: &[u8]) -> bool {
    VerifyingKey::from_public_key_der(spki).is_ok()
}

/// Trả về bộ đếm chữ ký của thiết bị nếu chữ ký hợp lệ.
pub fn verify_assertion(spki: &[u8], auth_data: &[u8], client_data: &[u8], sig_der: &[u8], rp_id: &str) -> Result<u32, &'static str> {
    if auth_data.len() < AUTH_DATA_MIN {
        return Err("authenticatorData quá ngắn.");
    }
    if auth_data[..32] != Sha256::digest(rp_id.as_bytes())[..] {
        return Err("Passkey thuộc tên miền khác.");
    }
    if auth_data[32] & FLAG_USER_PRESENT == 0 {
        return Err("Thiết bị chưa xác nhận có người dùng.");
    }
    let key = VerifyingKey::from_public_key_der(spki).map_err(|_| "Khóa công khai hỏng.")?;
    let sig = Signature::from_der(sig_der).map_err(|_| "Chữ ký không đúng định dạng.")?;
    let mut msg = auth_data.to_vec();
    msg.extend_from_slice(&Sha256::digest(client_data));
    key.verify(&msg, &sig).map_err(|_| "Chữ ký không khớp.")?;
    Ok(u32::from_be_bytes([auth_data[33], auth_data[34], auth_data[35], auth_data[36]]))
}

/// Bộ đếm phải tăng, trừ khi thiết bị không dùng bộ đếm (luôn 0, như iCloud Keychain).
pub fn counter_ok(stored: i64, new: u32) -> bool {
    (stored == 0 && new == 0) || i64::from(new) > stored
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_ids_and_counter() {
        assert_eq!(rp_id("nas.example.com:8098"), "nas.example.com");
        assert_eq!(rp_id("localhost"), "localhost");
        assert_eq!(rp_id("[::1]"), "[::1]");
        assert_eq!(normalize_cred_id("-_8="), normalize_cred_id("+/8"));
        assert!(normalize_cred_id("").is_none() && normalize_cred_id("a b").is_none());
        assert!(counter_ok(0, 0) && counter_ok(0, 1) && counter_ok(4, 5));
        assert!(!counter_ok(5, 5) && !counter_ok(5, 0));
    }
}
