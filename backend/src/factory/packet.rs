//! Đồ mang theo khi điều lệnh: bản chụp `.ai/PLAN-*.html` và gói chốt ý gọn cho Thread Factory.
use super::FactorySnapshot;
use crate::error::AppError;
use std::fs;
use std::path::{Path, PathBuf};

const PACKET_BYTES: usize = 4000;
const PLAN_BYTES: u64 = 5 * 1024 * 1024;

/// Cắt theo byte nhưng không xẻ ký tự.
fn clip(text: &str, max: usize) -> &str {
    let mut end = max.min(text.len());
    while !text.is_char_boundary(end) { end -= 1; }
    &text[..end]
}

/// `None` = không có kế hoạch HTML hợp lệ. Đường dẫn do agent khai nên chỉ nhận tệp nằm trong dự án.
pub fn snapshot_plan(data_dir: &Path, workspace: &Path, plan_path: &str, session_id: &str) -> Result<Option<PathBuf>, AppError> {
    let Ok(source) = fs::canonicalize(workspace.join(plan_path)) else { return Ok(None) };
    // `.ai/` của worktree là symlink về kho chính nên được tính là một gốc hợp lệ.
    let inside = [workspace.to_path_buf(), workspace.join(".ai")].iter()
        .filter_map(|r| fs::canonicalize(r).ok()).any(|r| source.starts_with(r));
    let html = source.extension().is_some_and(|e| e.eq_ignore_ascii_case("html"));
    if !inside || !html || !fs::metadata(&source).is_ok_and(|m| m.is_file() && m.len() <= PLAN_BYTES) {
        tracing::warn!("Bỏ qua bản chụp kế hoạch không hợp lệ: {plan_path}");
        return Ok(None);
    }
    let dir = data_dir.join("factory-plans");
    let target = dir.join(format!("{session_id}.html"));
    fs::create_dir_all(&dir).and_then(|()| fs::copy(&source, &target))
        .map_err(|e| AppError::Internal(format!("chụp kế hoạch: {e}")))?;
    Ok(Some(target))
}

/// Tin đầu tiên của Thread Factory, tối đa 4000 byte; phần tham chiếu luôn được giữ.
pub fn message(snap: &FactorySnapshot, source: &str, plan_copy: Option<&str>, brief: &str) -> String {
    let mut body = format!("[Điều lệnh Factory] {}\nPO đã duyệt kế hoạch; làm tuần tự từng mốc từ mốc đầu.", clip(&snap.title, 200));
    if let Some(plan) = &snap.plan {
        body.push_str(&format!("\n\nGoal: {}\n\nCác mốc:", clip(&plan.goal, 1200)));
        for m in &plan.milestones {
            body.push_str(&format!("\n- {} [{}] {} — đạt khi: {}", m.id, m.stage, clip(&m.title, 120), clip(&m.acceptance, 240)));
        }
    }
    if !brief.trim().is_empty() {
        body.push_str(&format!("\n\nGhi chú của PO: {}", clip(brief.trim(), 600)));
    }
    let mut tail = format!("\n\nPhiên: {} (xem đủ bằng factory_status)\nPhòng Trao đổi nguồn: {source}", snap.session_id);
    if let Some(path) = plan_copy {
        tail.push_str(&format!("\nBản chụp kế hoạch: {path}"));
    }
    let room = PACKET_BYTES.saturating_sub(tail.len());
    format!("{}{tail}", clip(&body, room))
}
