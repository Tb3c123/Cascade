//! Nút Kiểm tra: chạy thử server (xem `probe_run`), báo số tool hoặc lỗi.

use super::probe_cache::{self, ProbeBadge};
pub use super::probe_run::run;
use super::{entry_of, load, presets, resolve, Active};
use crate::config::AppConfig;
use crate::error::AppError;
use serde::Serialize;
use std::time::Instant;

#[derive(Serialize)]
pub struct ProbeResult {
    pub ok: bool,
    pub tools: Vec<String>,
    pub error: Option<String>,
    /// Bằng 0 khi chưa chạy được gì (thiếu khóa, thiếu tệp...).
    pub duration_ms: u64,
    pub tested_at: u64,
    pub slow_codex: bool,
}

pub(crate) fn fail(msg: impl Into<String>) -> ProbeResult {
    ProbeResult { ok: false, tools: vec![], error: Some(msg.into()), duration_ms: 0, tested_at: 0, slow_codex: false }
}

pub async fn test(cfg: &AppConfig, id: &str) -> Result<ProbeResult, AppError> {
    let s = load(cfg);
    let a = match s.custom.iter().find(|c| c.id() == id) {
        Some(c) => match c.resolve(cfg) {
            Ok(a) => a,
            Err(e) => return Ok(fail(e.to_string())),
        },
        None => {
            let p = presets::find(id).ok_or_else(|| AppError::NotFound(format!("Không có MCP {id}.")))?;
            if !super::available(cfg, p) {
                return Ok(fail(format!("Chưa dùng được: {}", p.needs)));
            }
            let a = resolve(cfg, p, &entry_of(&s, id));
            if p.secret_required && a.secret.is_none() {
                return Ok(fail("Cần nhập khóa trước."));
            }
            a
        }
    };
    Ok(measure(&a).await)
}

/// Chạy thử một server đã dựng sẵn và nhớ kết quả.
pub(crate) async fn measure(a: &Active) -> ProbeResult {
    let started = Instant::now();
    let (tools, error) = match run(a).await {
        Ok(tools) => (tools, None),
        Err(e) => (vec![], Some(e)),
    };
    let badge = ProbeBadge::new(error.is_none(), tools, started.elapsed().as_millis() as u64);
    probe_cache::put(a, badge.clone());
    let ProbeBadge { ok, tools, duration_ms, tested_at, slow_codex } = badge;
    ProbeResult { ok, tools, error, duration_ms, tested_at, slow_codex }
}
