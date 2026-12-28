//! `skills.json` và `skills/<slug>/SKILL.md`: một khóa chung cho mọi lượt sửa, ghi tệp tạm quyền 600 rồi `rename`.
//! Tệp hỏng thì báo lỗi và giữ nguyên, không ghi đè bằng cấu hình rỗng.

use super::{active, check::MAX_BYTES, valid_slug};
use crate::config::AppConfig;
use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

static LOCK: Mutex<()> = Mutex::new(());
/// Để hai lượt ghi cùng một tệp không đụng tên tạm.
static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Meta {
    pub clis: Vec<String>,
    pub enabled: bool,
    #[serde(default)]
    pub source_url: Option<String>,
    pub updated_at: i64,
}

impl Meta {
    pub fn on(&self, cli: &str) -> bool { self.enabled && self.clis.iter().any(|c| c == cli) }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Stored {
    #[serde(default)]
    pub index_hint: bool,
    #[serde(default)]
    pub skills: BTreeMap<String, Meta>,
}

fn io(e: std::io::Error) -> AppError { AppError::Internal(format!("Kho skill: {e}")) }
fn index_path(cfg: &AppConfig) -> PathBuf { cfg.data_dir.join("skills.json") }
pub fn skill_dir(cfg: &AppConfig, slug: &str) -> PathBuf { cfg.data_dir.join("skills").join(slug) }

pub fn load_strict(cfg: &AppConfig) -> Result<Stored, AppError> {
    let raw = match std::fs::read_to_string(index_path(cfg)) {
        Ok(raw) => raw,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Stored::default()),
        Err(e) => return Err(io(e)),
    };
    serde_json::from_str(&raw)
        .map_err(|_| AppError::Conflict("skills.json bị hỏng. Cascade giữ nguyên tệp; hãy sửa hoặc xoá rồi thử lại.".into()))
}

/// Cho chỗ chỉ đọc: tệp hỏng coi như chưa có skill.
pub fn load(cfg: &AppConfig) -> Stored { load_strict(cfg).unwrap_or_default() }

/// Ghi nguyên tử, chỉ chủ tiến trình đọc được.
pub fn write_private(path: &Path, body: &str) -> Result<(), AppError> { write_atomic(path, body.as_bytes(), 0o600) }

pub(super) fn write_atomic(path: &Path, body: &[u8], mode: u32) -> Result<(), AppError> {
    if let Some(dir) = path.parent() { std::fs::create_dir_all(dir).map_err(io)?; }
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".tmp.{}.{}", std::process::id(), TMP_SEQ.fetch_add(1, Ordering::Relaxed)));
    let tmp = PathBuf::from(name);
    let _ = std::fs::remove_file(&tmp);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, mode);
    #[cfg(not(unix))]
    let _ = mode;
    let done = opts.open(&tmp)
        .and_then(|mut f| { f.write_all(body)?; f.sync_all() })
        .and_then(|()| std::fs::rename(&tmp, path));
    if done.is_err() { let _ = std::fs::remove_file(&tmp); }
    done.map_err(io)
}

/// Đọc theo slug: không đi theo symlink ra ngoài kho, không đọc tệp quá lớn.
pub fn read_content(cfg: &AppConfig, slug: &str) -> Option<String> {
    if !valid_slug(slug) { return None; }
    let root = std::fs::canonicalize(cfg.data_dir.join("skills")).ok()?;
    let file = std::fs::canonicalize(skill_dir(cfg, slug).join("SKILL.md")).ok()?;
    if file != root.join(slug).join("SKILL.md") || std::fs::metadata(&file).ok()?.len() > MAX_BYTES as u64 { return None; }
    std::fs::read_to_string(file).ok()
}

/// Đọc, sửa, ghi rồi dựng lại `active-skills/` trong một lần giữ khóa; `f` báo lỗi thì không ghi `skills.json`.
pub fn modify<T>(cfg: &AppConfig, f: impl FnOnce(&mut Stored) -> Result<T, AppError>) -> Result<T, AppError> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = load_strict(cfg)?;
    let out = f(&mut s)?;
    let raw = serde_json::to_string_pretty(&s).map_err(|e| AppError::Internal(e.to_string()))?;
    write_private(&index_path(cfg), &raw)?;
    active::sync(cfg)?;
    Ok(out)
}

/// Dựng lại `active-skills/` từ kho hiện tại (dùng khi nguồn skill khác ngoài `skills.json` đổi).
#[allow(dead_code)] // Commit 2 gọi sau khi cài hoặc gỡ plugin.
pub fn resync(cfg: &AppConfig) -> Result<(), AppError> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    load_strict(cfg)?;
    active::sync(cfg)
}
