//! Environment-driven configuration with persistent local encryption key.

use crate::error::AppError;
use sha2::{Digest, Sha256};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub port: u16,
    pub db_path: PathBuf,
    pub data_dir: PathBuf,
    pub workspace_root: PathBuf,
    pub shared_dir: PathBuf,
    pub claude_home: PathBuf,
    pub codex_home: PathBuf,
    pub agy_bin: String,
    pub claude_bin: String,
    pub codex_bin: String,
    pub cookie_secure: bool,
    pub master_key: [u8; 32],
    pub static_dir: Option<PathBuf>,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, AppError> {
        let home = PathBuf::from(env::var("HOME").or_else(|_| env::var("USERPROFILE")).unwrap_or_else(|_| ".".into()));
        let data_dir = env_path_or(&home, "DATA_DIR", ".cascade");
        let db_path = env_path_or(&data_dir, "DB_PATH", "cascade.db");
        let workspace_root = env_path_or(&home, "WORKSPACE_ROOT", "Cascade-workspace");
        let _ = fs::create_dir_all(&workspace_root); // chạy tay lần đầu chưa có thư mục này
        let shared_dir = env_path_or(&workspace_root, "SHARED_DIR", "shared");
        let claude_home = env::var("CLAUDE_HOME").map_or_else(|_| home.join(".claude"), PathBuf::from);
        let codex_home = env::var("CODEX_HOME").map_or_else(|_| home.join(".codex"), PathBuf::from);
        let port = cfg_var("PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(8098);
        let agy_bin = cfg_var("AGY_BIN").unwrap_or_else(|_| "agy".to_string());
        let claude_bin = cfg_var("CLAUDE_BIN").unwrap_or_else(|_| "claude".to_string());
        let codex_bin = cfg_var("CODEX_BIN").unwrap_or_else(|_| "codex".to_string());
        let cookie_secure = matches!(
            cfg_var("COOKIE_SECURE").ok().as_deref(),
            Some("1" | "true" | "TRUE")
        );
        fs::create_dir_all(&data_dir).map_err(|e| AppError::Internal(format!("create data_dir: {e}")))?;
        let master_key = load_or_create_master_key(&data_dir)?;
        let static_dir = cfg_var("STATIC_DIR").ok()
            .map(|v| PathBuf::from(v.trim()))
            .filter(|p| !p.as_os_str().is_empty() && p.is_dir());
        Ok(Self {
            port,
            db_path,
            data_dir,
            workspace_root,
            shared_dir,
            claude_home,
            codex_home,
            agy_bin,
            claude_bin,
            codex_bin,
            cookie_secure,
            master_key,
            static_dir,
        })
    }

    pub fn attachments_dir(&self) -> PathBuf {
        self.data_dir.join("attachments")
    }

    pub fn sandbox_dir(&self, thread_id: &str) -> PathBuf {
        self.data_dir.join("sandbox").join(thread_id)
    }
}

/// Reads the `CASCADE_<suffix>` environment variable.
fn cfg_var(suffix: &str) -> Result<String, env::VarError> {
    env::var(format!("CASCADE_{suffix}"))
}

pub fn is_local_desktop() -> bool {
    matches!(cfg_var("LOCAL_DESKTOP").ok().as_deref(), Some("1" | "true" | "TRUE"))
}

fn env_path_or(base: &Path, suffix: &str, child: &str) -> PathBuf {
    match cfg_var(suffix) {
        Ok(v) if !v.trim().is_empty() => PathBuf::from(v),
        _ => base.join(child),
    }
}

fn load_or_create_master_key(data_dir: &Path) -> Result<[u8; 32], AppError> {
    if let Ok(raw) = cfg_var("MASTER_KEY") {
        if !raw.trim().is_empty() {
            let mut hasher = Sha256::new();
            hasher.update(raw.as_bytes());
            return Ok(hasher.finalize().into());
        }
    }
    let key_file = data_dir.join(".master_key");
    if key_file.is_file() {
        let content = fs::read_to_string(&key_file)
            .map_err(|e| AppError::Internal(format!("read master key: {e}")))?;
        let bytes = hex::decode(content.trim())
            .map_err(|e| AppError::Internal(format!("decode master key: {e}")))?;
        if bytes.len() == 32 {
            let mut out = [0u8; 32];
            out.copy_from_slice(&bytes);
            return Ok(out);
        }
    }
    let mut out = [0u8; 32];
    getrandom::getrandom(&mut out).map_err(|e| AppError::Internal(format!("rng master key: {e}")))?;
    write_secret_file(&key_file, &hex::encode(out))?;
    Ok(out)
}

#[cfg(unix)]
fn write_secret_file(path: &Path, hex_key: &str) -> Result<(), AppError> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| AppError::Internal(format!("open master key: {e}")))?;
    f.write_all(hex_key.as_bytes())
        .map_err(|e| AppError::Internal(format!("write master key: {e}")))
}

#[cfg(not(unix))]
fn write_secret_file(path: &Path, hex_key: &str) -> Result<(), AppError> {
    fs::write(path, hex_key).map_err(|e| AppError::Internal(format!("write master key: {e}")))
}
