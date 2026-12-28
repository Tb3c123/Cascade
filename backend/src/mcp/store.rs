//! Đọc và ghi `mcp.json`: một khóa chung cho mọi lượt đọc-sửa-ghi, ghi tệp tạm quyền 600 rồi `rename`.
//! Tệp hỏng thì báo lỗi và giữ nguyên, không bao giờ ghi đè bằng cấu hình rỗng.

use super::Stored;
use crate::config::AppConfig;
use crate::error::AppError;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::sync::Mutex;

static LOCK: Mutex<()> = Mutex::new(());

fn path(cfg: &AppConfig) -> PathBuf { cfg.data_dir.join("mcp.json") }

fn io(e: std::io::Error) -> AppError { AppError::Internal(format!("mcp.json: {e}")) }

/// Chưa có tệp là danh mục rỗng; có mà không đọc được là lỗi.
pub fn load_strict(cfg: &AppConfig) -> Result<Stored, AppError> {
    let raw = match std::fs::read_to_string(path(cfg)) {
        Ok(raw) => raw,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Stored::default()),
        Err(e) => return Err(io(e)),
    };
    serde_json::from_str(&raw).map_err(|e| {
        // Không đưa nội dung lỗi ra ngoài: serde có thể trích lại giá trị trong tệp.
        tracing::error!("mcp.json hỏng ở dòng {}, cột {}", e.line(), e.column());
        AppError::Conflict("mcp.json bị hỏng. Cascade giữ nguyên tệp; hãy sửa hoặc xoá rồi thử lại.".into())
    })
}

/// Cho chỗ chỉ đọc: tệp hỏng coi như chưa bật gì.
pub fn load(cfg: &AppConfig) -> Stored { load_strict(cfg).unwrap_or_default() }

fn write(cfg: &AppConfig, s: &Stored) -> Result<(), AppError> {
    let raw = serde_json::to_string_pretty(s).map_err(|e| AppError::Internal(e.to_string()))?;
    let tmp = path(cfg).with_extension(format!("json.tmp.{}", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    let done = opts.open(&tmp)
        .and_then(|mut f| { f.write_all(raw.as_bytes())?; f.sync_all() })
        .and_then(|()| std::fs::rename(&tmp, path(cfg)));
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done.map_err(io)
}

/// Đọc, sửa, ghi trong một lần giữ khóa; `f` báo lỗi thì không ghi gì.
pub fn modify<T>(cfg: &AppConfig, f: impl FnOnce(&mut Stored) -> Result<T, AppError>) -> Result<T, AppError> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = load_strict(cfg)?;
    let out = f(&mut s)?;
    write(cfg, &s)?;
    Ok(out)
}
