//! Argon2id password hashing and verification with minimum complexity check.

use crate::error::AppError;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;

pub const MIN_PASSWORD_LEN: usize = 10;

/// Ngưỡng riêng khi đặt lại mật khẩu bằng mã khôi phục.
pub const MIN_RECOVERY_PASSWORD_LEN: usize = 8;

pub fn validate_password_len(password: &str, min: usize) -> Result<(), AppError> {
    if password.chars().count() < min {
        return Err(AppError::BadRequest(format!("Mật khẩu phải có ít nhất {min} ký tự.")));
    }
    Ok(())
}

pub fn hash_password(password: &str) -> Result<String, AppError> {
    validate_password_len(password, MIN_PASSWORD_LEN)?;
    hash_unchecked(password)
}

/// Băm Argon2id, không kiểm tra độ dài: bên gọi phải tự gọi `validate_password_len` trước.
pub fn hash_unchecked(password: &str) -> Result<String, AppError> {
    let mut salt_bytes = [0u8; 16];
    getrandom::getrandom(&mut salt_bytes)
        .map_err(|e| AppError::Internal(format!("salt rng: {e}")))?;
    let salt = SaltString::encode_b64(&salt_bytes)
        .map_err(|e| AppError::Internal(format!("salt encode: {e}")))?;
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(format!("argon2 hash: {e}")))
}

pub fn verify_password(password: &str, encoded_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(encoded_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}
