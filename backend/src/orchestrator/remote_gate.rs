//! Lượt từ máy khác không chạy agy: agy chỉ có MCP cấu hình toàn cục, không có cờ tắt theo lượt.
use crate::error::AppError;
use crate::orchestrator::router::RouteCandidate;

pub const REMOTE_AGY_MSG: &str =
    "Lượt từ xa (Teams) tạm thời không hỗ trợ agy để bảo vệ MCP cá nhân. Hãy dùng claude hoặc codex.";

pub fn refusal() -> AppError {
    AppError::Conflict(REMOTE_AGY_MSG.into())
}

/// Loại agy khỏi ứng viên của lượt remote; chọn thẳng agy hoặc chỉ còn agy thì từ chối.
pub fn drop_agy(remote: bool, req_cli: &str, mut candidates: Vec<RouteCandidate>) -> Result<Vec<RouteCandidate>, AppError> {
    if !remote {
        return Ok(candidates);
    }
    if req_cli == "agy" {
        return Err(refusal());
    }
    let had_any = !candidates.is_empty();
    candidates.retain(|c| c.cli != "agy");
    if had_any && candidates.is_empty() {
        return Err(refusal());
    }
    Ok(candidates)
}
