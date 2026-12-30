//! Đọc và ghi `roles.json`: một khóa chung cho lượt đọc-sửa-ghi, ghi tệp tạm rồi `rename`.
//! Tệp hỏng thì báo lỗi và giữ nguyên, không ghi đè bằng cấu hình rỗng.

use super::RoleDef;
use crate::config::AppConfig;
use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::sync::Mutex;

static LOCK: Mutex<()> = Mutex::new(());

pub type Roles = BTreeMap<String, RoleDef>;

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Stored {
    pub version: u32,
    pub global: Roles,
    /// Khóa là mã dự án viết thường.
    pub projects: BTreeMap<String, Roles>,
}

impl Default for Stored {
    fn default() -> Self { Self { version: 1, global: Roles::new(), projects: BTreeMap::new() } }
}

fn path(cfg: &AppConfig) -> PathBuf { cfg.data_dir.join("roles.json") }

fn io(e: std::io::Error) -> AppError { AppError::Internal(format!("roles.json: {e}")) }

fn load_strict(cfg: &AppConfig) -> Result<Stored, AppError> {
    let raw = match std::fs::read_to_string(path(cfg)) {
        Ok(raw) => raw,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Stored::default()),
        Err(e) => return Err(io(e)),
    };
    serde_json::from_str(&raw).map_err(|e| {
        tracing::error!("roles.json hỏng ở dòng {}, cột {}", e.line(), e.column());
        AppError::Conflict("roles.json bị hỏng. Cascade giữ nguyên tệp; hãy sửa hoặc xoá rồi thử lại.".into())
    })
}

/// Cho chỗ chỉ đọc: tệp hỏng coi như chưa ghi đè gì.
pub fn load(cfg: &AppConfig) -> Stored { load_strict(cfg).unwrap_or_default() }

fn write(cfg: &AppConfig, s: &Stored) -> Result<(), AppError> {
    let raw = serde_json::to_string_pretty(s).map_err(|e| AppError::Internal(e.to_string()))?;
    std::fs::create_dir_all(&cfg.data_dir).map_err(io)?;
    let tmp = path(cfg).with_extension(format!("json.tmp.{}", std::process::id()));
    let done = std::fs::File::create(&tmp)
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
    s.projects.retain(|_, m| !m.is_empty());
    write(cfg, &s)?;
    Ok(out)
}

/// Dọn ghi đè khi xóa dự án.
pub fn forget_workspace(cfg: &AppConfig, workspace_id: &str) {
    let key = workspace_id.to_ascii_lowercase();
    if !load(cfg).projects.contains_key(&key) { return; }
    if let Err(e) = modify(cfg, |s| { s.projects.remove(&key); Ok(()) }) {
        tracing::warn!("Không dọn được vai riêng của dự án: {e}");
    }
}
