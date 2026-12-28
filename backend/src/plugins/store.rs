//! `plugins.json` và `plugins/<id>/<sha>/`. Khóa theo thứ tự PLUGINS → SKILLS; tệp hỏng thì giữ nguyên.

use super::{staging, Manifest};
use crate::config::AppConfig;
use crate::error::AppError;
use crate::skills::store::{resync, write_private};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

static PLUGINS: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plugin {
    pub url: String,
    pub sha: String,
    pub enabled: bool,
    pub clis: Vec<String>,
    pub updated_at: i64,
    #[serde(default)]
    pub mcp_states: BTreeMap<String, super::mcp::McpState>,
    #[serde(flatten)]
    pub manifest: Manifest,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Stored {
    #[serde(default)]
    pub plugins: BTreeMap<String, Plugin>,
}

fn path(cfg: &AppConfig) -> PathBuf { cfg.data_dir.join("plugins.json") }
pub fn plugin_dir(cfg: &AppConfig, id: &str) -> PathBuf { cfg.data_dir.join("plugins").join(id) }
pub fn version_dir(cfg: &AppConfig, id: &str, sha: &str) -> PathBuf { plugin_dir(cfg, id).join(sha) }

pub fn load_strict(cfg: &AppConfig) -> Result<Stored, AppError> {
    let raw = match fs::read_to_string(path(cfg)) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Stored::default()),
        Err(e) => return Err(AppError::Internal(format!("plugins.json: {e}"))),
    };
    serde_json::from_str(&raw)
        .map_err(|_| AppError::Conflict("plugins.json bị hỏng. Cascade giữ nguyên tệp; hãy sửa hoặc xoá rồi thử lại.".into()))
}

/// Cho chỗ chỉ đọc: tệp hỏng coi như chưa có plugin.
pub fn load(cfg: &AppConfig) -> Stored { load_strict(cfg).unwrap_or_default() }

fn write(cfg: &AppConfig, s: &Stored) -> Result<(), AppError> {
    let raw = serde_json::to_string_pretty(s).map_err(|e| AppError::Internal(e.to_string()))?;
    write_private(&path(cfg), &raw)
}

/// Sửa, ghi rồi dựng lại `active-skills/`; dựng lỗi thì trả `plugins.json` về bản cũ.
pub fn modify<T>(cfg: &AppConfig, f: impl FnOnce(&mut Stored) -> Result<T, AppError>) -> Result<T, AppError> {
    let _guard = PLUGINS.lock().unwrap_or_else(|e| e.into_inner());
    let old = load_strict(cfg)?;
    let mut s = old.clone();
    let out = f(&mut s)?;
    write(cfg, &s)?;
    if let Err(e) = resync(cfg) {
        write(cfg, &old)?;
        let _ = resync(cfg);
        return Err(e);
    }
    Ok(out)
}

/// Lúc khởi động: dọn staging hết hạn và các phiên bản không còn được trỏ tới.
pub fn cleanup(cfg: &AppConfig) {
    let _guard = PLUGINS.lock().unwrap_or_else(|e| e.into_inner());
    staging::cleanup(cfg);
    let Ok(s) = load_strict(cfg) else { return };
    for e in fs::read_dir(cfg.data_dir.join("plugins")).into_iter().flatten().flatten() {
        let id = e.file_name().to_string_lossy().into_owned();
        if id.starts_with('.') { continue; }
        let Some(p) = s.plugins.get(&id) else {
            let _ = fs::remove_dir_all(e.path());
            continue;
        };
        for v in fs::read_dir(e.path()).into_iter().flatten().flatten() {
            if v.file_name() != p.sha.as_str() { let _ = fs::remove_dir_all(v.path()); }
        }
    }
    if let Err(e) = resync(cfg) { tracing::warn!("Không dựng lại được active-skills: {e}"); }
}
