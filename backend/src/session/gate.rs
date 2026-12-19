//! Khi nào phải gửi lại khối ngữ cảnh. claude: mọi lượt (system prompt không nằm trong lịch sử).
//! agy, codex: phiên mới, khi khối đổi, hoặc sau mỗi `EVERY` lượt (phòng CLI tự nén hội thoại).

use super::header;
use crate::db::cli_session_repo::CliSessionRow;
use sha2::{Digest, Sha256};

const EVERY: i64 = 10;

fn hash(block: &str) -> String { hex::encode(Sha256::digest(block.as_bytes())) }

pub fn due(session: &CliSessionRow, cli: &str, block: &str) -> bool {
    cli == "claude" || session.ctx_hash.as_deref() != Some(&hash(block)) || session.turn_count - session.ctx_turn >= EVERY
}

/// Dấu vân tay của khối ngữ cảnh đã nằm trong prompt, để ghi lại sau khi CLI nhận.
pub fn sent_hash(prompt: &str) -> Option<String> {
    let start = prompt.find(header::START)?;
    header::split(&prompt[start..]).0.map(hash)
}
