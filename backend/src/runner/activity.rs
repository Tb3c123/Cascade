//! Đồng hồ của một lượt chạy, chỉ giữ trong RAM: bước đang làm và lần cuối có tín hiệu. Mốc giờ tính bằng giây.
use super::{process::StreamSignal, stream::{RunChannel, RunHub}};
use crate::auth::unix_now;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;

/// Trần số công cụ mở cùng lúc: CLI không báo kết thúc thì bỏ cái cũ nhất.
const MAX_OPEN_TOOLS: usize = 32;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RunInfo {
    pub run_id: String,
    pub started_at: i64,
    /// Công cụ đang chạy; `None` khi model đang nghĩ hoặc viết.
    pub step: Option<String>,
    pub step_started_at: Option<i64>,
    pub last_event_at: i64,
    /// Lead còn worker con sống: im lặng lúc này là bình thường.
    pub waiting_workers: bool,
}

struct OpenTool { id: String, name: String, at: i64 }

pub struct Activity { started_at: i64, last_event_at: i64, tools: Vec<OpenTool> }

fn finished(phase: &str) -> bool {
    let p = phase.to_lowercase();
    ["done", "complete", "success", "finish", "ended", "error", "fail", "cancel"].iter().any(|k| p.contains(k))
}

impl Activity {
    pub fn new(now: i64) -> Self { Self { started_at: now, last_event_at: now, tools: Vec::new() } }

    fn step(&self) -> Option<(&str, i64)> { self.tools.last().map(|t| (t.name.as_str(), t.at)) }

    /// Trả `true` khi bước hiện tại đổi. Cập nhật lặp lại của cùng một công cụ không đặt lại đồng hồ bước.
    pub fn observe(&mut self, sig: &StreamSignal, now: i64) -> bool {
        self.last_event_at = now;
        let StreamSignal::Tool { tool_id, name, phase, .. } = sig else { return false };
        let before = self.step().map(|(n, at)| (n.to_string(), at));
        let open = self.tools.iter().position(|t| t.id == *tool_id);
        if finished(phase) {
            if let Some(i) = open { self.tools.remove(i); }
        } else if !name.is_empty() && open.is_none_or(|i| self.tools[i].name != *name) {
            if let Some(i) = open { self.tools.remove(i); }
            if self.tools.len() >= MAX_OPEN_TOOLS { self.tools.remove(0); }
            self.tools.push(OpenTool { id: tool_id.clone(), name: name.clone(), at: now });
        }
        before.as_ref().map(|(n, at)| (n.as_str(), *at)) != self.step()
    }

    /// Phần đổi theo từng sự kiện, để ghép vào thẻ worker.
    pub fn fields(&self) -> Value {
        json!({ "step": self.step().map(|s| s.0), "step_started_at": self.step().map(|s| s.1), "last_event_at": self.last_event_at })
    }
}

impl RunChannel {
    pub fn observe(&self, sig: &StreamSignal) {
        self.activity.lock().unwrap_or_else(|e| e.into_inner()).observe(sig, unix_now());
    }

    pub fn info(&self, run_id: &str) -> RunInfo {
        let waiting_workers = !self.running_workers().is_empty();
        let a = self.activity.lock().unwrap_or_else(|e| e.into_inner());
        RunInfo {
            run_id: run_id.into(), started_at: a.started_at, last_event_at: a.last_event_at, waiting_workers,
            step: a.step().map(|s| s.0.to_string()), step_started_at: a.step().map(|s| s.1),
        }
    }

    /// Dữ liệu của sự kiện `run_snapshot`, phát đầu mỗi lần nối SSE.
    pub fn snapshot(&self, run_id: &str) -> Value {
        let live = !self.is_finished();
        json!({ "server_now": unix_now(), "run_id": run_id, "run_info": live.then(|| self.info(run_id)),
            "workers": if live { self.running_workers() } else { Vec::new() } })
    }
}

impl RunHub {
    /// Lượt đang chạy của mỗi thread, `thread_id` → thông tin; trùng thì lấy lượt mới nhất.
    pub fn live_infos(&self) -> HashMap<String, RunInfo> {
        let mut out: HashMap<String, RunInfo> = HashMap::new();
        for (run_id, ch) in self.all().into_iter().filter(|(_, c)| !c.is_finished()) {
            let info = ch.info(&run_id);
            if out.get(ch.thread_id()).is_none_or(|old| old.started_at <= info.started_at) {
                out.insert(ch.thread_id().to_string(), info);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(id: &str, name: &str, phase: &str) -> StreamSignal {
        StreamSignal::Tool { tool_id: id.into(), name: name.into(), phase: phase.into(), summary: String::new() }
    }

    #[test]
    fn step_clock_follows_open_tools_only() {
        let mut a = Activity::new(10);
        assert!(!a.observe(&StreamSignal::Token("x".into()), 12) && a.step().is_none());
        assert!(a.observe(&tool("1", "Bash", "started"), 20));
        assert!(!a.observe(&tool("1", "Bash", "running"), 90), "cùng công cụ: đồng hồ bước giữ nguyên");
        assert_eq!(a.fields(), json!({ "step": "Bash", "step_started_at": 20, "last_event_at": 90 }));
        assert!(a.observe(&tool("2", "Read", "started"), 95));
        assert!(a.observe(&tool("2", "", "completed"), 96), "claude báo xong không kèm tên");
        assert_eq!(a.step(), Some(("Bash", 20)), "công cụ song song còn lại vẫn là bước đang chạy");
        assert!(a.observe(&tool("1", "", "error"), 97) && a.step().is_none());
        assert!(!a.observe(&tool("9", "Edit", "completed"), 98), "chỉ có sự kiện xong thì không mở bước");
        assert_eq!((a.started_at, a.last_event_at), (10, 98));
    }
}
