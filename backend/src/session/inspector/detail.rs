//! Ghép số trong DB, cấu hình đang gắn và kết quả đo thành thẻ của từng CLI.

use super::{attached, cache::{Entry, Key}, compacted, estimate, merge, ContextCliDetail, Groups, Rotate};
use crate::config::AppConfig;
use crate::db::{cli_session_repo::{self, CliSessionRow}, thread_repo::{self, ThreadRow}, usage_repo};
use crate::error::AppError;
use crate::history::segments;
use crate::orchestrator::settings::load_settings;
use crate::session::{compact, header, resume, rotate};
use crate::state::AppState;
use sha2::{Digest, Sha256};

const ORDER: [&str; 3] = ["claude", "agy", "codex"];
const REMOTE_NOTE: &str = "Lượt từ máy khác: không gắn MCP, skill hay tệp ghi nhớ của máy này.";

/// Mọi thứ cần để dựng thẻ của một CLI, trừ kết quả đo.
pub struct View {
    thread: ThreadRow,
    cli: &'static str,
    session: Option<CliSessionRow>,
    model: String,
    setting: u64,
    segment: Option<i64>,
    running: bool,
    groups: Groups,
    header: String,
    codex_window: Option<i64>,
    compacted: Option<i64>,
}

/// `(CLI đang dùng, 3 thẻ)`, CLI đang dùng đứng đầu.
pub async fn all(st: &AppState, id: &str) -> Result<(&'static str, Vec<ContextCliDetail>), AppError> {
    let views = load(st, id, &ORDER).await?;
    let picked = ORDER.into_iter().find(|c| views[0].thread.preferred_cli == *c);
    let recent = || views.iter().filter_map(|v| Some((v.session.as_ref()?.updated_at, v.cli))).max().map(|x| x.1);
    let active = picked.or_else(recent).unwrap_or(if views[0].thread.is_remote_run { "claude" } else { "agy" });
    let mut out: Vec<ContextCliDetail> = views.iter().map(|v| v.build(st)).collect();
    out.sort_by_key(|d| d.cli != active);
    Ok((active, out))
}

pub async fn one(st: &AppState, id: &str, cli: &'static str) -> Result<View, AppError> {
    load(st, id, &[cli]).await?.pop().ok_or_else(|| AppError::Internal("thiếu dữ liệu ngữ cảnh".into()))
}

async fn load(st: &AppState, id: &str, clis: &[&'static str]) -> Result<Vec<View>, AppError> {
    let (tid, clis) = (id.to_string(), clis.to_vec());
    let mut views = st.db.run(move |conn| {
        let thread = thread_repo::get_thread(conn, &tid)?.ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
        let (cfg, models) = (load_settings(conn)?, usage_repo::latest_models(conn, &tid)?);
        let sessions = cli_session_repo::list_cli_sessions(conn, &tid)?;
        let running = cli_session_repo::has_active_run(conn, &tid)?;
        clis.into_iter().map(|cli| Ok(View {
            session: sessions.iter().find(|s| s.cli == cli).cloned(),
            model: resume::model_of(&thread, &cfg, cli, models.get(cli)),
            setting: cfg.context_guard.rotate_tokens.of(cli),
            segment: segments::number_of(conn, &tid, cli)?,
            thread: thread.clone(), cli, running, groups: Groups::default(), header: String::new(), codex_window: None, compacted: None,
        })).collect::<Result<Vec<_>, AppError>>()
    }).await?;
    let config = st.config.clone();
    tokio::task::spawn_blocking(move || {
        views.iter_mut().for_each(|v| v.read_files(&config));
        views
    }).await.map_err(|e| AppError::Internal(format!("đọc ngữ cảnh: {e}")))
}

impl View {
    fn read_files(&mut self, cfg: &AppConfig) {
        self.groups = attached::groups(cfg, &self.thread, self.cli);
        self.header = header::build(&self.thread, cfg, self.cli);
        let Some(s) = &self.session else { return };
        match self.cli {
            "claude" => self.compacted = compacted::last(cfg, &s.native_id),
            "codex" => self.codex_window = crate::storage::scan::codex_window(&cfg.codex_home.join("sessions"), &s.native_id),
            _ => {}
        }
    }

    pub fn thread(&self) -> &ThreadRow { &self.thread }
    pub fn running(&self) -> bool { self.running }
    pub fn set_running(&mut self) { self.running = true; }

    /// Chỉ băm phần thật sự vào ngữ cảnh: `MEMORY.md` đổi liên tục nhưng không tự nạp.
    pub fn key(&self) -> Option<Key> {
        let s = self.session.as_ref()?;
        let g = &self.groups;
        let ids = |items: &[super::Item]| items.iter().map(|i| i.id.clone()).collect::<Vec<_>>();
        let loaded: Vec<_> = g.memory.iter().filter(|m| m.loaded).map(|m| (&m.path, m.tokens)).collect();
        let raw = format!("{:?}", (ids(&g.mcp), ids(&g.skills), loaded, &self.header, &self.thread.execution_mode));
        Some(Key {
            thread_id: self.thread.id.clone(), cli: self.cli.into(), native_id: s.native_id.clone(), turn_count: s.turn_count,
            ctx_tokens: s.ctx_tokens, model: self.model.clone(), config_hash: hex::encode(Sha256::digest(raw)),
        })
    }

    pub fn build(&self, st: &AppState) -> ContextCliDetail {
        let (entry, busy) = self.key().map(|k| st.inspector.peek(&k)).unwrap_or_default();
        self.build_with(entry, busy)
    }

    pub fn build_with(&self, entry: Option<Entry>, busy: bool) -> ContextCliDetail {
        let (s, read) = (self.session.as_ref(), self.session.as_ref().and_then(|s| s.ctx_tokens));
        let tokens = read.unwrap_or(0);
        let window = rotate::window(self.cli, &self.model, tokens, self.codex_window);
        let window_source = if self.codex_window.is_some() { "session" }
            else if self.cli == "claude" && window > rotate::window(self.cli, &self.model, 0, None) { "inferred" } else { "model" };
        let rotates = rotate::enabled() && s.is_none_or(|s| s.created_by_app);
        let limit = if rotates { rotate::heavy_limit(self.cli, &self.model, tokens, self.codex_window, self.setting) } else { 0 };
        let loaded: i64 = self.groups.memory.iter().filter(|m| m.loaded).filter_map(|m| m.tokens).sum();
        let base = [("system_prompt", "Ngữ cảnh Cascade", estimate::tokens(&self.header)), ("memory_files", "Tệp ghi nhớ", loaded)];
        let compact_reason = compact::unsupported(self.cli);
        let mut d = ContextCliDetail {
            cli: self.cli.into(), has_session: s.is_some(), native_id: s.map(|s| s.native_id.clone()),
            model: Some(self.model.clone()).filter(|m| !m.is_empty()), turn_count: s.map_or(0, |s| s.turn_count),
            state: if s.is_none() { "no_session" } else if self.running { "running" } else if busy { "measuring" } else { "idle" },
            used: read, window, window_source,
            rotate: Rotate { setting: self.setting, limit, remaining: read.filter(|_| limit > 0).map(|n| (limit - n).max(0)) },
            last_compacted_at: self.compacted, segment: self.segment.filter(|_| s.is_some()),
            compact_supported: compact_reason.is_none(), compact_reason,
            breakdown: estimate::breakdown(read, window, &base), groups: self.groups.clone(),
            note: self.thread.is_remote_run.then(|| REMOTE_NOTE.into()),
        };
        if let Some(e) = entry { merge::apply(&mut d, e); }
        d
    }
}
