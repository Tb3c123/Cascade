//! Tự làm mới phiên CLI ngay trong chat: phiên quá nặng hoặc đã nguội thì lượt này mở phiên mới kèm cầu nối 0 token.
//! Chỉ bỏ phiên khỏi danh sách trong bộ nhớ. Dòng trong DB chỉ bị thay khi CLI đã báo mã phiên mới (`forward::bind`),
//! nên 429 hoặc lỗi trước lúc đó không làm mất phiên cũ.

use super::context_size::model_context_window;
use crate::auth::unix_now;
use crate::config::AppConfig;
use crate::db::{cli_session_repo::CliSessionRow, thread_repo::ThreadRow, Db};
use crate::error::AppError;
use crate::runner::question;
use rusqlite::{params, Connection, OptionalExtension};

/// Phiên ít lượt hơn mức này thì mở lại chỉ tốn thêm, và chặn việc xoay liên tục.
const MIN_TURNS: i64 = 6;
const FALLBACK_TURNS: i64 = 40;
const STALE_SECS: i64 = 6 * 3600;
const STALE_TOKENS: i64 = 100_000;
const CLAUDE_HEAVY: i64 = 250_000;
const AGY_HEAVY: i64 = 400_000;
/// claude cửa sổ 200K, và codex khi không đọc được cửa sổ.
const SMALL_HEAVY: i64 = 140_000;
const SMALL_WINDOW: i64 = 200_000;
const CODEX_PCT: i64 = 60;

/// Phiên vừa bị bỏ và lý do: `heavy` | `stale` | `turns`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rotation { pub reason: &'static str, pub old_native_id: String }

/// Công tắc khẩn: `CASCADE_ROTATE=0` tắt hẳn.
fn enabled() -> bool {
    std::env::var("CASCADE_ROTATE").map_or(true, |v| v.trim() != "0")
}

fn heavy_limit(cli: &str, model: &str, tokens: i64, codex_window: Option<i64>) -> i64 {
    match cli {
        "agy" => AGY_HEAVY,
        "codex" => codex_window.filter(|w| *w > 0).map_or(SMALL_HEAVY, |w| w * CODEX_PCT / 100),
        // Tên model không phải lúc nào cũng ghi "1m": đọc quá 200K thì chắc chắn là cửa sổ lớn.
        "claude" if model_context_window(cli, model) > SMALL_WINDOW as u64 || tokens > SMALL_WINDOW => CLAUDE_HEAVY,
        _ => SMALL_HEAVY,
    }
}

/// Lý do cần làm mới, chỉ xét riêng phiên này; `None` = dùng tiếp.
pub fn due(s: &CliSessionRow, model: &str, codex_window: Option<i64>, now: i64) -> Option<&'static str> {
    if !s.created_by_app || s.turn_count < MIN_TURNS { return None; }
    let Some(tokens) = s.ctx_tokens else { return (s.turn_count >= FALLBACK_TURNS).then_some("turns") };
    if tokens >= heavy_limit(&s.cli, model, tokens, codex_window) { return Some("heavy"); }
    (tokens >= STALE_TOKENS && now - s.updated_at >= STALE_SECS).then_some("stale")
}

/// Lượt ngay trước `seq` đã xong trọn vẹn và không còn câu hỏi chờ người dùng trả lời.
fn settled(conn: &Connection, thread_id: &str, seq: i64) -> Result<bool, AppError> {
    let last: Option<(String, String, String)> = conn.query_row(
        "SELECT role, status, content FROM messages WHERE thread_id = ?1 AND seq < ?2 ORDER BY seq DESC LIMIT 1",
        params![thread_id, seq], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    ).optional().map_err(|e| AppError::Internal(format!("đọc lượt trước: {e}")))?;
    Ok(last.is_some_and(|(role, status, text)| role == "assistant" && status == "complete" && !text.contains(question::Q_START)))
}

async fn codex_window(config: &AppConfig, s: &CliSessionRow) -> Option<i64> {
    if s.cli != "codex" || s.ctx_tokens.is_none() { return None; }
    let (dir, id) = (config.codex_home.join("sessions"), s.native_id.clone());
    tokio::task::spawn_blocking(move || crate::storage::scan::codex_window(&dir, &id)).await.ok().flatten()
}

/// Gọi ngay sau `store::drop_lost`. `seq`: tin người dùng của lượt này. Bỏ phiên khỏi `sessions` nếu cần làm mới,
/// để lượt chạy như phiên mới tinh; kết quả phải đưa vào `forward::Turn`.
pub async fn apply(
    db: &Db, config: &AppConfig, thread: &ThreadRow, (cli, model): (&str, &str), seq: i64, strict_read_only: bool,
    sessions: &mut Vec<CliSessionRow>,
) -> Option<Rotation> {
    if strict_read_only || thread.kind == "team_ping" || !enabled() { return None; }
    let at = sessions.iter().position(|s| s.cli == cli && s.created_by_app && s.turn_count >= MIN_TURNS)?;
    let window = codex_window(config, &sessions[at]).await;
    let reason = due(&sessions[at], model, window, unix_now())?;
    let tid = thread.id.clone();
    if !db.run(move |conn| settled(conn, &tid, seq)).await.unwrap_or(false) { return None; }
    let old = sessions.remove(at);
    tracing::info!("Làm mới phiên {cli} của {}: {reason}, {} lượt, {:?} token", thread.id, old.turn_count, old.ctx_tokens);
    Some(Rotation { reason, old_native_id: old.native_id })
}
