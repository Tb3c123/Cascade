//! Khôi phục đăng nhập: cờ `RESET_AUTH` trong thư mục dữ liệu và mã dùng một lần.

use crate::auth::{random_bytes, sha256_hex};
use crate::db::{recovery_repo, Db};
use crate::error::AppError;
use std::path::Path;

pub const CODE_COUNT: usize = 8;
const CODE_LEN: usize = 12;
const FLAG_NAMES: [&str; 2] = ["RESET_AUTH", "RESET_AUTH.txt"];
/// 32 ký tự (5 bit mỗi ký tự), bỏ I, O, 0, 1 vì dễ đọc nhầm.
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Tệp cờ tồn tại thì xóa cấu hình đăng nhập rồi xóa tệp; dữ liệu khác giữ nguyên.
/// Lỗi chỉ ghi log, không chặn khởi động. Xóa DB lỗi thì để lại cờ cho lần sau.
pub async fn apply_reset_flag(data_dir: &Path, db: &Db) -> bool {
    let flags: Vec<_> = FLAG_NAMES.iter().map(|n| data_dir.join(n)).filter(|p| p.exists()).collect();
    if flags.is_empty() {
        return false;
    }
    if let Err(e) = db.run(recovery_repo::wipe_auth).await {
        tracing::error!("Có cờ RESET_AUTH nhưng không xóa được cấu hình đăng nhập: {e}");
        return false;
    }
    tracing::warn!("RESET_AUTH: đã xóa mật khẩu, phiên, Passkey và mã khôi phục. Mở giao diện để đặt lại.");
    for path in flags {
        // CasaOS Files có thể tạo nhầm thành thư mục rỗng.
        let removed = if path.is_dir() { std::fs::remove_dir(&path) } else { std::fs::remove_file(&path) };
        if let Err(e) = removed {
            tracing::error!("Không xóa được {}: {e}. Hãy xóa tay, nếu không lần khởi động sau sẽ đặt lại nữa.", path.display());
        }
    }
    true
}

/// Mã dạng `XXXX-XXXX-XXXX`, 60 bit ngẫu nhiên.
pub fn generate_code() -> Result<String, AppError> {
    let raw = random_bytes::<CODE_LEN>()?;
    let chars: Vec<char> = raw.iter().map(|b| ALPHABET[(b & 31) as usize] as char).collect();
    Ok(chars.chunks(4).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join("-"))
}

/// Băm sau khi chuẩn hóa: chấp nhận chữ thường, thiếu gạch nối, thừa khoảng trắng.
pub fn hash_code(input: &str) -> String {
    let clean: String = input.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect();
    sha256_hex(&clean)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_shape_and_normalization() {
        let code = generate_code().unwrap();
        assert_eq!(code.len(), 14);
        assert!(code.split('-').count() == 3 && code.split('-').all(|p| p.len() == 4));
        assert_eq!(hash_code(&code), hash_code(&format!(" {} ", code.replace('-', "").to_lowercase())));
        assert_ne!(hash_code(&code), hash_code(&generate_code().unwrap()));
    }
}
