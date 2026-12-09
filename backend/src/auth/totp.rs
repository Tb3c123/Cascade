//! Pure-Rust RFC 6238 TOTP (SHA-1, 6 digits, 30s) and authenticated secret storage.

use crate::auth::random_bytes;
use crate::error::AppError;
use hmac::{Hmac, Mac};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

type HmacSha1 = Hmac<Sha1>;
type HmacSha256 = Hmac<Sha256>;

const BASE32_ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
pub const TOTP_PERIOD: u64 = 30;

pub fn base32_encode(data: &[u8]) -> String {
    let mut out = String::new();
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for &b in data {
        buf = (buf << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(BASE32_ALPHABET[((buf >> bits) & 0x1f) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(BASE32_ALPHABET[((buf << (5 - bits)) & 0x1f) as usize] as char);
    }
    out
}

pub fn otpauth_uri(issuer: &str, account: &str, secret: &[u8]) -> String {
    let b32 = base32_encode(secret);
    format!(
        "otpauth://totp/{issuer}:{account}?secret={b32}&issuer={issuer}&algorithm=SHA1&digits=6&period={TOTP_PERIOD}"
    )
}

pub fn totp_at_step(secret: &[u8], step: u64) -> Result<String, AppError> {
    let mut mac = <HmacSha1 as Mac>::new_from_slice(secret)
        .map_err(|e| AppError::Internal(format!("totp hmac init: {e}")))?;
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = (hash[19] & 0x0f) as usize;
    let bin = (u32::from(hash[offset] & 0x7f) << 24)
        | (u32::from(hash[offset + 1]) << 16)
        | (u32::from(hash[offset + 2]) << 8)
        | u32::from(hash[offset + 3]);
    Ok(format!("{:06}", bin % 1_000_000))
}

pub fn verify_totp_code(
    secret: &[u8],
    code: &str,
    now_secs: u64,
    last_used_step: Option<i64>,
) -> Result<Option<i64>, AppError> {
    let clean = code.trim();
    if clean.len() != 6 || !clean.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(None);
    }
    let current_step = now_secs / TOTP_PERIOD;
    for delta in [-1_i64, 0, 1] {
        let candidate_i = (current_step as i64) + delta;
        if candidate_i < 0 {
            continue;
        }
        if let Some(last) = last_used_step {
            if candidate_i <= last {
                continue;
            }
        }
        let expected = totp_at_step(secret, candidate_i as u64)?;
        if bool::from(expected.as_bytes().ct_eq(clean.as_bytes())) {
            return Ok(Some(candidate_i));
        }
    }
    Ok(None)
}

pub fn encrypt_secret(master_key: &[u8; 32], secret: &[u8]) -> Result<Vec<u8>, AppError> {
    let nonce = random_bytes::<16>()?;
    let mut ciphertext = xor_keystream(master_key, &nonce, secret);
    let tag = compute_tag(master_key, &nonce, &ciphertext)?;
    let mut blob = Vec::with_capacity(16 + ciphertext.len() + 32);
    blob.extend_from_slice(&nonce);
    blob.append(&mut ciphertext);
    blob.extend_from_slice(&tag);
    Ok(blob)
}

pub fn decrypt_secret(master_key: &[u8; 32], blob: &[u8]) -> Result<Vec<u8>, AppError> {
    if blob.len() <= 48 {
        return Err(AppError::Internal("corrupt totp secret blob".to_string()));
    }
    let (nonce, rest) = blob.split_at(16);
    let (ciphertext, tag) = rest.split_at(rest.len() - 32);
    let expected = compute_tag(master_key, nonce, ciphertext)?;
    if !bool::from(expected.ct_eq(tag)) {
        return Err(AppError::Internal("totp secret integrity check failed".to_string()));
    }
    Ok(xor_keystream(master_key, nonce, ciphertext))
}

fn xor_keystream(master_key: &[u8; 32], nonce: &[u8], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    for (idx, chunk) in data.chunks(32).enumerate() {
        let mut h = Sha256::new();
        h.update(master_key);
        h.update(nonce);
        h.update((idx as u32).to_be_bytes());
        let pad = h.finalize();
        for (b, k) in chunk.iter().zip(pad.iter()) {
            out.push(b ^ k);
        }
    }
    out
}

fn compute_tag(master_key: &[u8; 32], nonce: &[u8], data: &[u8]) -> Result<[u8; 32], AppError> {
    let mut mac = <HmacSha256 as Mac>::new_from_slice(master_key)
        .map_err(|e| AppError::Internal(format!("tag mac: {e}")))?;
    mac.update(nonce);
    mac.update(data);
    Ok(mac.finalize().into_bytes().into())
}
