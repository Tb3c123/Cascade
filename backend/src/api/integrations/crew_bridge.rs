//! Cầu nối `delegate_to_cli` → Bàn tròn: cập nhật ghế và ghi nhật ký của phiên đã duyệt.
use crate::auth::unix_now;
use crate::db::crew_repo::{self, CrewMember, MemberPatch};
use crate::session::visible::visible;
use crate::state::AppState;
use std::time::{Duration, Instant};

const SUMMARY_CHARS: usize = 160;
const ASSIGN_CHARS: usize = 300;
const HANDOFF_CHARS: usize = 400;
const THROTTLE: Duration = Duration::from_millis(1500);

/// Gộp khoảng trắng/xuống dòng rồi cắt theo số ký tự.
fn clip(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    flat.chars().take(max - 1).chain(['…']).collect()
}

fn last_line(text: &str) -> &str {
    text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("")
}

fn patch(state: Option<&str>, summary: String) -> MemberPatch {
    MemberPatch { state: state.map(Into::into), cli: None, worktree_branch: None, thinking_summary: Some(summary) }
}

/// Ưu tiên đúng vai trò (`dev-backend` = `backend`), sau đó cùng CLI; trong mỗi nhóm ưu tiên ghế đang chờ.
fn pick<'a>(members: &'a [CrewMember], role: &str, cli: &str) -> Option<&'a CrewMember> {
    let norm = |r: &str| {
        let r = r.trim().to_lowercase();
        r.strip_prefix("dev-").map(str::to_string).unwrap_or(r)
    };
    let wanted = norm(role);
    let best = |ok: &dyn Fn(&CrewMember) -> bool| {
        members.iter().filter(|m| ok(m)).min_by_key(|m| match m.state.as_str() { "standby" => 0, "working" => 2, _ => 1 })
    };
    best(&|m| !wanted.is_empty() && norm(&m.role) == wanted).or_else(|| best(&|m| m.cli == cli))
}

/// Trả về `(session_id, tên ghế)` nếu Thread có phiên Bàn tròn đã duyệt và khớp được ghế.
pub async fn on_delegate_start(st: &AppState, thread_id: &str, role: &str, cli: &str, prompt: &str) -> Option<(String, String)> {
    if thread_id.is_empty() {
        return None;
    }
    let (tid, role, cli) = (thread_id.to_string(), role.to_string(), cli.to_string());
    let summary = clip(prompt.lines().find(|l| !l.trim().is_empty()).unwrap_or(""), SUMMARY_CHARS);
    let task = clip(prompt, ASSIGN_CHARS);
    let found = st.db.run(move |conn| {
        let Some(snap) = crew_repo::get_latest(conn, &tid)? else { return Ok(None) };
        let (sid, now) = (snap.session.id, unix_now());
        // Giao việc không tự duyệt kế hoạch: phiên `proposed` chờ người dùng.
        if snap.session.status != "active" {
            return Ok(None);
        }
        let Some(name) = pick(&snap.members, &role, &cli).map(|m| m.name.clone()) else { return Ok(None) };
        crew_repo::update_member(conn, &sid, &name, patch(Some("working"), summary), now)?;
        crew_repo::post_message(conn, &sid, crew_repo::LEAD, &name, "assign", &task, now)?;
        Ok(Some((sid, name)))
    }).await;
    found.unwrap_or_else(|e| {
        tracing::warn!("Không đồng bộ được Bàn tròn khi giao việc: {e}");
        None
    })
}

pub async fn on_delegate_progress(st: &AppState, session_id: &str, member_name: &str, summary: &str) {
    let (sid, name, p) = (session_id.to_string(), member_name.to_string(), patch(None, clip(summary, SUMMARY_CHARS)));
    if let Err(e) = st.db.run(move |conn| crew_repo::update_member(conn, &sid, &name, p, unix_now())).await {
        tracing::warn!("Không cập nhật được tiến độ ghế Bàn tròn: {e}");
    }
}

/// `status`: `done`, `cancelled` (ghế về chờ) hoặc `error`.
pub async fn on_delegate_finish(st: &AppState, session_id: &str, member_name: &str, status: &str, text: &str) {
    let (seat, prefix, fallback) = match status {
        "done" => ("done", "", "Đã xong."),
        "cancelled" => ("standby", "Đã dừng: ", "theo yêu cầu."),
        _ => ("error", "Lỗi: ", "worker không trả về nội dung."),
    };
    let shown = visible(text);
    let body = if shown.is_empty() { fallback } else { shown.as_str() };
    let report = format!("{prefix}{body}");
    let (sid, name) = (session_id.to_string(), member_name.to_string());
    let p = patch(Some(seat), clip(&report, SUMMARY_CHARS));
    let note = clip(&report, HANDOFF_CHARS);
    let done = st.db.run(move |conn| {
        let now = unix_now();
        crew_repo::update_member(conn, &sid, &name, p, now)?;
        // Phiên đã đóng giữa chừng thì chỉ cập nhật ghế, không ghi thêm tin.
        crew_repo::post_message(conn, &sid, &name, crew_repo::LEAD, "handoff", &note, now).map(|_| ())
    }).await;
    if let Err(e) = done {
        tracing::warn!("Không ghi được bàn giao Bàn tròn: {e}");
    }
}

/// Hết lượt chính mà phiên đã chạy và không còn ghế nào làm việc thì tự đóng.
pub async fn auto_finish_if_idle(st: &AppState, thread_id: &str) {
    if thread_id.is_empty() {
        return;
    }
    let tid = thread_id.to_string();
    let closed = st.db.run(move |conn| {
        let Some(snap) = crew_repo::get_latest(conn, &tid)? else { return Ok(()) };
        // Factory có cổng PO riêng, không tự đóng theo lượt chat.
        if snap.session.mode == crate::factory::MODE { return Ok(()) }
        let busy = snap.members.iter().any(|m| m.state == "working");
        let used = snap.members.iter().any(|m| m.state != "standby") || !snap.messages.is_empty();
        if snap.session.status == "active" && !busy && used {
            crew_repo::set_status(conn, &tid, &snap.session.id, "done", unix_now())?;
        }
        Ok(())
    }).await;
    if let Err(e) = closed {
        tracing::warn!("Không tự đóng được phiên Bàn tròn: {e}");
    }
}

/// Ghế đang theo dõi trong lúc worker chạy, giới hạn nhịp ghi DB.
pub(super) struct LiveSeat {
    st: AppState,
    seat: Option<(String, String)>,
    last: Option<Instant>,
}

impl LiveSeat {
    pub(super) fn new(st: &AppState, seat: Option<(String, String)>) -> Self {
        Self { st: st.clone(), seat, last: None }
    }

    /// `thinking` là phần suy nghĩ/tool đã gom; lấy dòng mới nhất.
    pub(super) async fn tick(&mut self, thinking: &str) {
        let Some((sid, name)) = &self.seat else { return };
        if self.last.is_some_and(|t| t.elapsed() < THROTTLE) {
            return;
        }
        self.last = Some(Instant::now());
        on_delegate_progress(&self.st, sid, name, last_line(thinking)).await;
    }
}
