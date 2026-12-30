//! Kiểm định nghĩa vai trước khi ghi.

use super::{RoleDef, MAX_PROMPT_BYTES};
use crate::error::AppError;

const MAX_LIST: usize = 16;

fn slug(s: &str, min: usize) -> bool {
    let ok = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    (min..=40).contains(&s.len()) && s.starts_with(ok) && s.chars().all(|c| ok(c) || c == '_' || c == '-')
}

fn bad(msg: impl Into<String>) -> AppError { AppError::BadRequest(msg.into()) }

pub(super) fn id(id: &str) -> Result<(), AppError> {
    if slug(id, 2) { Ok(()) } else {
        Err(bad("Mã vai phải dài 2–40 ký tự, chỉ gồm chữ thường, số, '-' hoặc '_', bắt đầu bằng chữ hoặc số."))
    }
}

pub(super) fn def(d: &RoleDef) -> Result<(), AppError> {
    if d.name.trim().is_empty() || d.name.chars().count() > 80 {
        return Err(bad("Tên vai không được trống và tối đa 80 ký tự."));
    }
    if d.prompt.len() > MAX_PROMPT_BYTES {
        return Err(bad(format!("Lời dặn vượt quá {MAX_PROMPT_BYTES} byte.")));
    }
    for (label, value, allowed) in [
        ("Tầng", &d.stage, &["plan", "dev", "qc", "deliver"][..]),
        ("CLI", &d.cli, &["auto", "agy", "claude", "codex"][..]),
        ("Tier", &d.tier, &["light", "balanced", "deep", "orchestrator"][..]),
        ("Quyền", &d.permission, &["read_only", "verify", "write"][..]),
    ] {
        if !allowed.contains(&value.as_str()) {
            return Err(bad(format!("{label} không hợp lệ: chọn một trong {}.", allowed.join(", "))));
        }
    }
    if d.aliases.len() > 8 || !d.aliases.iter().all(|a| slug(a, 1)) {
        return Err(bad("Tối đa 8 alias, mỗi alias viết thường không dấu cách."));
    }
    if d.skills.len() > MAX_LIST || d.skills.iter().any(|s| s.len() > 80) {
        return Err(bad("Tối đa 16 skill, mỗi tên không quá 80 ký tự."));
    }
    if d.when.chars().count() > 500 || d.description.chars().count() > 500 {
        return Err(bad("Mô tả và mục 'khi nào dùng' tối đa 500 ký tự."));
    }
    Ok(())
}
