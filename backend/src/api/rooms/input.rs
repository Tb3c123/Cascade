//! Kiểm tra dữ liệu vào và sinh mã cho Teams Room.
use crate::auth::{random_bytes, random_hex, unix_now};
use crate::error::AppError;
use axum::async_trait;
use axum::extract::{FromRequest, Request};
use axum::Json;
use serde::de::DeserializeOwned;

/// `Json` với thông báo lỗi tiếng Việt.
pub struct Input<T>(pub T);

#[async_trait]
impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for Input<T> {
    type Rejection = AppError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(value)) => Ok(Self(value)),
            Err(_) => Err(AppError::BadRequest("Dữ liệu gửi lên không hợp lệ.".into())),
        }
    }
}

pub fn optional(value: &str, label: &str, max: usize) -> Result<String, AppError> {
    let v = value.trim();
    if v.chars().count() > max {
        return Err(AppError::BadRequest(format!("{label} dài quá {max} ký tự.")));
    }
    Ok(v.to_string())
}

pub fn required(value: &str, label: &str, max: usize) -> Result<String, AppError> {
    let v = optional(value, label, max)?;
    if v.is_empty() {
        return Err(AppError::BadRequest(format!("{label} không được để trống.")));
    }
    Ok(v)
}

/// Link do máy khác gửi: chặn `javascript:`, `data:`… chỉ nhận http(s) hoặc đường dẫn tương đối.
pub fn link(value: &str) -> Result<String, AppError> {
    let v = optional(value, "Đường dẫn báo cáo", 2000)?;
    let head = v.split(['/', '?', '#']).next().unwrap_or("").to_ascii_lowercase();
    let bad_scheme = head.contains(':') && head != "http:" && head != "https:";
    if bad_scheme || v.chars().any(char::is_control) {
        return Err(AppError::BadRequest("Đường dẫn báo cáo chỉ nhận http hoặc https.".into()));
    }
    Ok(v)
}

pub fn new_id(prefix: &str) -> Result<String, AppError> {
    Ok(format!("{prefix}_{}", random_hex::<8>()?))
}

/// Mã mời `TEAM-XXXX-XXXX` (bỏ ký tự dễ nhầm) và hạn dùng, mặc định 72 giờ.
pub fn new_invite(ttl_hours: Option<i64>) -> Result<(String, i64), AppError> {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let chars: String = random_bytes::<8>()?.iter().map(|b| ALPHABET[(b % 32) as usize] as char).collect();
    let hours = ttl_hours.unwrap_or(72).clamp(1, 720);
    Ok((format!("TEAM-{}-{}", &chars[..4], &chars[4..]), unix_now() + hours * 3600))
}
