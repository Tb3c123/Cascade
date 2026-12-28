//! Trạng thái tự cập nhật kit, lưu ở `CASCADE_DATA_DIR/kit_update.json` (ghi tệp tạm rồi `rename`).
//! Đây là thứ duy nhất API trả cho giao diện: không có nhánh, SHA, remote hay danh sách commit.

use crate::config::AppConfig;
use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

static LOCK: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct KitUpdate {
    pub auto: bool,
    /// ok | checking | waiting_idle | local_edits | diverged | offline | local_only | error
    pub state: String,
    pub checked_at: Option<i64>,
    pub updated_at: Option<i64>,
    pub message: Option<String>,
    pub conflict_files: usize,
    pub sync_error: Option<String>,
}

impl Default for KitUpdate {
    fn default() -> Self {
        Self { auto: true, state: "ok".into(), checked_at: None, updated_at: None, message: None, conflict_files: 0, sync_error: None }
    }
}

impl KitUpdate {
    pub(super) fn set(&mut self, state: &str, message: &str) {
        self.state = state.into();
        self.message = Some(message.into());
    }
}

fn path(cfg: &AppConfig) -> PathBuf { cfg.data_dir.join("kit_update.json") }

pub fn load(cfg: &AppConfig) -> KitUpdate {
    std::fs::read_to_string(path(cfg)).ok().and_then(|r| serde_json::from_str(&r).ok()).unwrap_or_default()
}

/// Đọc, sửa, ghi dưới một khóa; trả trạng thái vừa lưu.
pub fn modify(cfg: &AppConfig, f: impl FnOnce(&mut KitUpdate)) -> Result<KitUpdate, AppError> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = load(cfg);
    f(&mut s);
    let fail = |e: std::io::Error| AppError::Internal(format!("kit_update.json: {e}"));
    let raw = serde_json::to_string_pretty(&s).map_err(|e| AppError::Internal(e.to_string()))?;
    let tmp = path(cfg).with_extension("json.tmp");
    std::fs::create_dir_all(&cfg.data_dir).map_err(fail)?;
    std::fs::write(&tmp, raw).map_err(fail)?;
    std::fs::rename(&tmp, path(cfg)).map_err(fail)?;
    Ok(s)
}
