//! agy chỉ có cấu hình MCP toàn cục (không có cờ theo lượt chạy), nên mỗi lần đổi danh mục thì gỡ phần
//! Cascade đã thêm rồi thêm lại các server đang bật cho agy, bằng `agy mcp remove/add` chính chủ.

use super::attach::header;
use super::{active, load, save, Active};
use crate::config::AppConfig;
use std::process::Command;

fn add_args(a: &Active) -> Vec<String> {
    let p = a.preset;
    let mut args = vec!["mcp".to_string(), "add".to_string()];
    for (k, v) in &a.env {
        args.extend(["-e".into(), format!("{k}={v}")]);
    }
    if p.is_http() {
        if let Some((h, v)) = header(a) { args.extend(["-H".into(), format!("{h}: {v}")]); }
        args.extend([p.id.to_string(), p.url.to_string()]);
        return args;
    }
    if let (Some(super::presets::Secret::Env(name)), Some(key)) = (p.secret.as_ref(), a.secret.as_ref()) {
        args.extend(["-e".into(), format!("{name}={key}")]);
    }
    args.extend([p.id.to_string(), "--".to_string(), p.command.to_string()]);
    args.extend(a.args.iter().cloned());
    args
}

/// Trả về danh sách lỗi (rỗng là xong). Không bao giờ đưa khóa vào thông báo lỗi.
pub fn sync(cfg: &AppConfig) -> Vec<String> {
    let mut stored = load(cfg);
    let mut errors = Vec::new();
    for name in &stored.agy_synced {
        let _ = Command::new(&cfg.agy_bin).args(["mcp", "remove", name]).output();
    }
    let mut added = Vec::new();
    for a in active(cfg, "agy") {
        match Command::new(&cfg.agy_bin).args(add_args(&a)).output() {
            Ok(o) if o.status.success() => added.push(a.preset.id.to_string()),
            Ok(o) => errors.push(format!("agy không thêm được {}: mã thoát {}", a.preset.name, o.status.code().unwrap_or(-1))),
            Err(e) => errors.push(format!("Không chạy được agy: {e}")),
        }
    }
    stored.agy_synced = added;
    if let Err(e) = save(cfg, &stored) {
        errors.push(e.to_string());
    }
    errors
}
