//! Giới hạn của một phiên CLI: số lượt quyết định mức cảnh báo, số token để nhắc và để `rotate` làm mới phiên.
//! Mỗi CLI trong chat là một phiên riêng, tính riêng và không cộng dồn.

use crate::{config::AppConfig, db::cli_session_repo::CliSessionRow, runner::RunSpec};
use crate::error::AppError;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::HashMap;

mod limits;
mod rotate_tokens;
pub use limits::{model_context_window, ContextGuardConfig, RemindTokens};
pub use rotate_tokens::RotateTokens;

/// Số token model đọc ở một lần gọi; `None` nếu dòng không phải câu trả lời chính (sub-agent, lỗi tự sinh).
pub fn of_claude(line: &Value) -> Option<i64> {
    let side = line["isSidechain"] == true || line.get("parent_tool_use_id").is_some_and(|p| !p.is_null());
    if line["type"] != "assistant" || side { return None; }
    let usage = line.pointer("/message/usage")?;
    let total: i64 = ["input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"].iter()
        .filter_map(|k| usage.get(k).and_then(Value::as_i64)).sum();
    (total > 0).then_some(total)
}

/// codex không in kích thước ngữ cảnh ra stdout, chỉ ghi vào tệp phiên.
pub fn of_codex(line: &Value) -> Option<i64> {
    line.pointer("/payload/info/last_token_usage/input_tokens").and_then(Value::as_i64).filter(|n| *n > 0)
}

pub async fn measure_codex(config: &AppConfig, spec: &RunSpec, native_id: Option<&str>) -> Option<i64> {
    if spec.cli != "codex" || spec.ephemeral { return None; }
    let (dir, id) = (config.codex_home.join("sessions"), native_id?.to_string());
    tokio::task::spawn_blocking(move || crate::storage::scan::codex_context(&dir, &id)).await.ok().flatten()
}

/// agy ghi số token của từng lần gọi vào bản ghi hội thoại; đọc lỗi thì coi như không đo được.
pub async fn measure_agy(config: &AppConfig, spec: &RunSpec, native_id: Option<&str>) -> Option<i64> {
    if spec.cli != "agy" || spec.ephemeral { return None; }
    let path = crate::storage::preview::transcript_path(config, native_id?);
    tokio::task::spawn_blocking(move || crate::storage::agy::context_of(&path)).await.ok().flatten()
}

/// Đo sau lượt cho CLI không in kích thước ngữ cảnh ra stdout.
pub async fn measure(config: &AppConfig, spec: &RunSpec, native_id: Option<&str>) -> Option<i64> {
    measure_codex(config, spec, native_id).await.or(measure_agy(config, spec, native_id).await)
}

pub fn verdict(turns: i64, cfg: &ContextGuardConfig) -> &'static str {
    if turns >= i64::from(cfg.rollover_turns) { return "rollover_due"; }
    if turns >= i64::from(cfg.warn_turns) { "warn" } else { "none" }
}

/// Phiên kèm mức hiện tại theo cài đặt đang lưu, để tải lại trang vẫn thấy cảnh báo.
pub fn with_levels(sessions: Vec<CliSessionRow>, cfg: &ContextGuardConfig) -> Vec<Value> {
    levels(sessions, cfg, &HashMap::new())
}

/// `models`: model gần nhất của từng CLI, thiếu thì coi như model thường.
fn levels(sessions: Vec<CliSessionRow>, cfg: &ContextGuardConfig, models: &HashMap<String, String>) -> Vec<Value> {
    sessions.into_iter().map(|s| {
        let mut row = json!(s);
        row["guard"] = json!(verdict(s.turn_count, cfg));
        let reason = super::compact::unsupported(&s.cli);
        row["compact_supported"] = json!(reason.is_none());
        row["compact_reason"] = json!(reason);
        let model = models.get(&s.cli).map_or("", String::as_str);
        row["over_tokens"] = json!(cfg.over_tokens(&s.cli, model, s.ctx_tokens));
        row["remind_limit"] = json!(cfg.effective_limit(&s.cli, model, s.ctx_tokens));
        row
    }).collect()
}

pub fn levels_for(conn: &Connection, thread_id: &str, cfg: &ContextGuardConfig) -> Result<Vec<Value>, AppError> {
    let sessions = crate::db::cli_session_repo::list_cli_sessions(conn, thread_id)?;
    Ok(levels(sessions, cfg, &crate::db::usage_repo::latest_models(conn, thread_id)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn counts_cache_and_skips_sub_agents() {
        let usage = json!({"input_tokens": 2, "cache_read_input_tokens": 9502, "cache_creation_input_tokens": 12965, "output_tokens": 50});
        let line = |parent: Value| json!({"type": "assistant", "parent_tool_use_id": parent, "message": {"usage": usage}});
        assert_eq!(of_claude(&line(Value::Null)), Some(22469));
        assert_eq!(of_claude(&line(json!("toolu_1"))), None);
        assert_eq!(of_claude(&json!({"type": "assistant", "isSidechain": true, "message": {"usage": usage}})), None);
        assert_eq!(of_claude(&json!({"type": "assistant", "message": {"usage": {"input_tokens": 0}}})), None);
        assert_eq!(of_claude(&json!({"type": "result", "usage": usage})), None);
    }

    #[test]
    fn only_turns_decide_the_verdict() {
        let cfg = ContextGuardConfig { warn_turns: 20, rollover_turns: 30, ..Default::default() };
        assert_eq!([19, 20, 29, 30].map(|n| verdict(n, &cfg)), ["none", "warn", "warn", "rollover_due"]);
    }

    #[test]
    fn levels_report_the_limit_in_force() {
        let row = |cli: &str, ctx_tokens| CliSessionRow {
            thread_id: "t".into(), cli: cli.into(), native_id: "n".into(), created_by_app: true,
            last_message_seq: None, turn_count: 1, est_bytes: 0, updated_at: 0, ctx_tokens, ctx_hash: None, ctx_turn: 0,
        };
        let limits = |rows: Vec<Value>| rows.iter().map(|r| r["remind_limit"].as_u64().unwrap()).collect::<Vec<_>>();
        let sessions = || vec![row("claude", None), row("claude", Some(332_000)), row("codex", Some(1)), row("agy", None)];
        let mut cfg = ContextGuardConfig::default();
        assert_eq!(limits(with_levels(sessions(), &cfg)), [140_000, 700_000, 140_000, 700_000]);
        let models = HashMap::from([("claude".to_string(), "sonnet[1m]".to_string())]);
        assert_eq!(limits(levels(sessions(), &cfg, &models)), [700_000, 700_000, 140_000, 700_000]);
        cfg.manual_remind = true;
        cfg.remind_tokens = RemindTokens { claude: 250_000, codex: 0, agy: 450_000 };
        assert_eq!(limits(with_levels(sessions(), &cfg)), [250_000, 250_000, 0, 450_000]);
    }
}
