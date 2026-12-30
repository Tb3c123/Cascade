//! Gom sự kiện đọc được từ stdout/stderr của CLI vào `ProcessOutcome` và phát tín hiệu cho giao diện.
use super::process::{ProcessOutcome, StreamSignal};
use super::{is_side_effect_tool, looks_rate_limited, parse_line, question, CliEvent, RunSpec};
use crate::skills::live::SkillHit;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// Dòng không đổi ra sự kiện nào (vd claude đang soạn một tệp dài) vẫn chứng tỏ CLI còn sống; báo thưa để khỏi tốn.
const BEAT: Duration = Duration::from_secs(1);

pub(super) struct Sink<'a> {
    spec: &'a RunSpec,
    tx: mpsc::UnboundedSender<StreamSignal>,
    pub(super) res: ProcessOutcome,
    thinking: String,
    stderr_tail: String,
    saw_delta: bool,
    beat: Option<Instant>,
}

impl<'a> Sink<'a> {
    pub(super) fn new(spec: &'a RunSpec, tx: mpsc::UnboundedSender<StreamSignal>) -> Self {
        Self { spec, tx, res: ProcessOutcome::default(), thinking: String::new(), stderr_tail: String::new(), saw_delta: false, beat: None }
    }

    fn send(&self, sig: StreamSignal) { let _ = self.tx.send(sig); }

    fn alive(&mut self) {
        if self.beat.is_some_and(|t| t.elapsed() < BEAT) { return; }
        self.beat = Some(Instant::now());
        self.send(StreamSignal::Alive);
    }

    pub(super) fn skill(&self, hit: SkillHit) { self.send(StreamSignal::Skill(hit)); }

    pub(super) fn stderr(&mut self, line: &str) {
        self.alive();
        if looks_rate_limited(line) && self.res.rate_limited.is_none() { self.res.rate_limited = Some((60, line.to_string())); }
        if self.stderr_tail.len() < 512 { self.stderr_tail.push_str(line); self.stderr_tail.push('\n'); }
    }

    pub(super) fn stdout(&mut self, line: &str) {
        let events = parse_line(&self.spec.cli, line);
        if events.iter().all(|e| matches!(e, CliEvent::SessionId(_) | CliEvent::Context(_))) { self.alive(); }
        for ev in events { self.event(ev); }
    }

    fn text(&mut self, t: String) {
        self.res.had_visible_output = true;
        self.res.full_text.push_str(&t);
        self.send(StreamSignal::Token(t));
    }

    fn event(&mut self, ev: CliEvent) {
        match ev {
            CliEvent::SessionId(sid) => {
                if !self.spec.ephemeral && self.res.session_id.as_ref() != Some(&sid) { self.send(StreamSignal::Session(sid.clone())); }
                self.res.session_id = Some(sid);
            }
            CliEvent::DeltaText(t) => { self.saw_delta = true; self.text(t); }
            CliEvent::FallbackText(t) => if !self.saw_delta { self.text(t); },
            CliEvent::Thinking(t) => {
                self.thinking.push_str(&t);
                self.res.had_visible_output = true;
                self.send(StreamSignal::Thinking(t));
            }
            CliEvent::Question(q) => {
                self.res.had_visible_output = true;
                question::append_tag(&mut self.res.full_text, &q);
                self.send(StreamSignal::Question(q));
            }
            CliEvent::Tool { tool_id, name, phase, summary } => {
                if is_side_effect_tool(&name) { self.res.had_side_effect = true; }
                self.res.had_visible_output = true;
                self.send(StreamSignal::Tool { tool_id, name, phase, summary });
            }
            CliEvent::Usage { in_tok, out_tok, cost_micro_usd } => {
                self.res.usage = Some((in_tok, out_tok, cost_micro_usd));
                self.send(StreamSignal::Usage { in_tok, out_tok, cost_micro_usd });
            }
            CliEvent::Context(n) => self.res.context_tokens = Some(n),
            CliEvent::RateLimited { retry_after, detail } => self.res.rate_limited = Some((retry_after, detail)),
            CliEvent::ErrorText(e) => self.res.fatal = Some(e),
        }
    }

    /// Chốt kết quả theo mã thoát; `None` là tiến trình bị dừng mà chưa kịp nhặt.
    pub(super) fn finish(self, exit: Option<std::process::ExitStatus>) -> ProcessOutcome {
        let mut res = self.res;
        res.exit_code = exit.and_then(|s| s.code());
        let failed = exit.is_some_and(|s| !s.success());
        if !res.cancelled && failed && res.rate_limited.is_none() && res.fatal.is_none() {
            let msg = self.stderr_tail.trim();
            res.fatal = Some(if msg.is_empty() { format!("CLI thoát với mã {}", res.exit_code.unwrap_or(-1)) } else { msg.to_string() });
        }
        if !self.thinking.is_empty() {
            res.full_text = format!("[CASCADE_THINKING]{}[/CASCADE_THINKING]\n{}", self.thinking, res.full_text);
        }
        res
    }
}
