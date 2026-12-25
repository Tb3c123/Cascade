//! Authentication primitives: Argon2id password, RFC 6238 TOTP, sessions, CSRF.

pub mod flows;
pub mod middleware;
pub mod oauth_http;
pub mod password;
pub mod recovery;
pub mod session;
pub mod totp;
pub mod webauthn;

use crate::error::AppError;
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn random_bytes<const N: usize>() -> Result<[u8; N], AppError> {
    let mut buf = [0u8; N];
    getrandom::getrandom(&mut buf).map_err(|e| AppError::Internal(format!("rng: {e}")))?;
    Ok(buf)
}

pub fn random_hex<const N: usize>() -> Result<String, AppError> {
    Ok(hex::encode(random_bytes::<N>()?))
}

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}
