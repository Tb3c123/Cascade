//! Kiểm `ls-tree` trước khi ghi ra đĩa: chặn submodule và quá giới hạn, bỏ qua symlink, chỉ ghi tệp thường.

use super::FileRec;
use crate::error::AppError;
use std::fs;
use std::path::Path;

pub const MAX_ENTRIES: usize = 500;
pub const MAX_TOTAL: u64 = 25 * 1024 * 1024;

#[derive(Debug, Default)]
pub struct Tree {
    pub files: Vec<FileRec>,
    pub symlinks: Vec<String>,
}

fn bad(msg: impl Into<String>) -> AppError { AppError::BadRequest(msg.into()) }

/// Đường dẫn tương đối an toàn: không `..`, không tuyệt đối, không `.git`.
pub fn safe_path(p: &str) -> bool {
    !p.is_empty() && !p.contains(['\\', '\0', ':'])
        && p.split('/').all(|c| !matches!(c, "" | "." | "..") && !c.eq_ignore_ascii_case(".git"))
}

pub fn parse(raw: &[u8]) -> Result<Tree, AppError> {
    let mut tree = Tree::default();
    let (mut count, mut total) = (0usize, 0u64);
    for rec in raw.split(|b| *b == 0).filter(|r| !r.is_empty()) {
        let rec = std::str::from_utf8(rec).map_err(|_| bad("Repo có tên tệp không phải UTF-8."))?;
        let (meta, path) = rec.split_once('\t').ok_or_else(|| bad("Không đọc được cây tệp."))?;
        let cols: Vec<&str> = meta.split_whitespace().collect();
        let [mode, _, oid, size] = cols[..] else { return Err(bad("Không đọc được cây tệp.")) };
        if mode == "160000" { return Err(bad(format!("Chưa hỗ trợ repo có submodule ({path})."))); }
        if !safe_path(path) { return Err(bad("Repo có đường dẫn tệp không an toàn.")); }
        count += 1;
        total = total.saturating_add(size.parse().unwrap_or(0));
        if count > MAX_ENTRIES { return Err(bad(format!("Repo quá {MAX_ENTRIES} tệp."))); }
        if total > MAX_TOTAL { return Err(bad("Repo quá 25 MB.")); }
        match mode {
            "120000" => tree.symlinks.push(path.to_string()),
            "100644" | "100755" | "100664" => {
                tree.files.push(FileRec { path: path.to_string(), oid: oid.to_string(), exec: mode == "100755" })
            }
            _ => return Err(bad("Repo có loại tệp không hỗ trợ.")),
        }
    }
    Ok(tree)
}

/// Ghi đầu ra `cat-file --batch` (đúng thứ tự `files`) vào `dest`.
pub fn write(dest: &Path, files: &[FileRec], mut batch: &[u8]) -> Result<(), AppError> {
    let io = |e: std::io::Error| AppError::Internal(format!("Ghi tệp plugin: {e}"));
    let broken = || AppError::Internal("Đầu ra git cat-file không khớp.".into());
    fs::create_dir_all(dest).map_err(io)?;
    for f in files {
        let nl = batch.iter().position(|b| *b == b'\n').ok_or_else(broken)?;
        let header = std::str::from_utf8(&batch[..nl]).map_err(|_| broken())?;
        let size: usize = header.strip_prefix(&format!("{} blob ", f.oid)).and_then(|s| s.parse().ok()).ok_or_else(broken)?;
        let body = batch.get(nl + 1..nl + 1 + size).ok_or_else(broken)?;
        let path = dest.join(&f.path);
        if let Some(dir) = path.parent() { fs::create_dir_all(dir).map_err(io)?; }
        fs::write(&path, body).map_err(io)?;
        #[cfg(unix)]
        if f.exec {
            fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).map_err(io)?;
        }
        batch = batch.get(nl + 2 + size..).ok_or_else(broken)?;
    }
    Ok(())
}
