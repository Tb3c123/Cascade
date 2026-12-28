//! agy chỉ có cấu hình MCP toàn cục (không có cờ theo lượt chạy), nên mỗi lần đổi danh mục thì gỡ phần
//! Cascade đã thêm rồi thêm lại các server đang bật cho agy, bằng `agy mcp remove/add` chính chủ.

use super::attach::header;
use super::{active, load_strict, modify, Active};
use crate::config::AppConfig;
use std::process::Command;
use std::sync::Mutex;

/// Hai lượt đồng bộ không được xen nhau. Khóa này khác khóa `mcp.json` để lúc chạy agy vẫn lưu được.
static SYNC: Mutex<()> = Mutex::new(());

fn add_args(a: &Active) -> Vec<String> {
    let mut args = vec!["mcp".to_string(), "add".to_string()];
    for (k, v) in &a.env {
        args.extend(["-e".into(), format!("{k}={v}")]);
    }
    if a.is_http() {
        if let Some((h, v)) = header(a) { args.extend(["-H".into(), format!("{h}: {v}")]); }
        args.extend([a.id.clone(), a.url.clone()]);
        return args;
    }
    if let (Some(super::Key::Env(name)), Some(key)) = (a.key.as_ref(), a.secret.as_ref()) {
        args.extend(["-e".into(), format!("{name}={key}")]);
    }
    args.extend([a.id.clone(), "--".to_string(), a.command.clone()]);
    args.extend(a.args.iter().cloned());
    args
}

/// Trả về danh sách lỗi (rỗng là xong). Không bao giờ đưa khóa vào thông báo lỗi.
pub fn sync(cfg: &AppConfig) -> Vec<String> {
    let _one = SYNC.lock().unwrap_or_else(|e| e.into_inner());
    // Tệp hỏng thì không gỡ hay thêm gì trong agy.
    let before = match load_strict(cfg) {
        Ok(s) => s.agy_synced,
        Err(e) => return vec![e.to_string()],
    };
    let mut errors = Vec::new();
    for name in &before {
        let _ = Command::new(&cfg.agy_bin).args(["mcp", "remove", name]).output();
    }
    let mut added = Vec::new();
    let mut servers = active(cfg, "agy");
    let stitch_key = crate::api::integrations::stitch::load_stitch_key(cfg);
    if !stitch_key.is_empty() {
        servers.push(Active {
            id: "mcp-stitch".into(), name: "Stitch".into(), command: String::new(),
            url: "https://stitch.googleapis.com/mcp".into(), args: vec![], env: vec![],
            key: Some(super::Key::Header { name: "X-Goog-Api-Key".into(), prefix: String::new() }),
            secret: Some(stitch_key),
        });
    }
    for a in servers {
        match Command::new(&cfg.agy_bin).args(add_args(&a)).output() {
            Ok(o) if o.status.success() => added.push(a.id.clone()),
            Ok(o) => errors.push(format!("agy không thêm được {}: mã thoát {}", a.name, o.status.code().unwrap_or(-1))),
            Err(e) => errors.push(format!("Không chạy được agy: {e}")),
        }
    }
    // Đọc lại bản mới nhất, chỉ thay `agy_synced`.
    if let Err(e) = modify(cfg, |s| { s.agy_synced = added; Ok(()) }) {
        errors.push(e.to_string());
    }
    errors
}
