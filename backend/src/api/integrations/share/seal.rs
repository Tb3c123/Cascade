//! Che token chia sẻ trước khi lưu DB: XOR với HMAC-SHA256(master_key, id).
use hmac::{Hmac, Mac};
use sha2::Sha256;

const TOKEN_LEN: usize = 32;

fn xor_pad(key: &[u8; 32], id: &str, data: &[u8]) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(id.as_bytes());
    let pad = mac.finalize().into_bytes();
    data.iter().zip(pad.iter()).map(|(d, p)| d ^ p).collect()
}

/// `token` là chuỗi hex 32 ký tự từ `random_hex::<16>()`.
pub fn seal(key: &[u8; 32], id: &str, token: &str) -> String {
    hex::encode(xor_pad(key, id, token.as_bytes()))
}

/// Trả `None` nếu dữ liệu hỏng hoặc khóa đã đổi.
pub fn open(key: &[u8; 32], id: &str, enc: &str) -> Option<String> {
    let raw = hex::decode(enc).ok().filter(|b| b.len() == TOKEN_LEN)?;
    String::from_utf8(xor_pad(key, id, &raw))
        .ok()
        .filter(|t| t.bytes().all(|b| b.is_ascii_hexdigit()))
}
