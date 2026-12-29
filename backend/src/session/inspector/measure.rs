//! Chạy `/context` trên bản sao của phiên claude: không gọi model, không ghi thêm vào phiên gốc.

use super::{detail, parse::{self, Measured}, ContextCliDetail};
use crate::db::{cli_session_repo::has_active_run, thread_repo::ThreadRow};
use crate::error::AppError;
use crate::runner::process::spawn_kill_group;
use crate::session::resume::{self, Target};
use crate::state::AppState;
use serde_json::Value;
use std::{process::{Output, Stdio}, time::Duration};
use tokio::process::Command;

const CLI: &str = "claude";
const LIMIT: Duration = Duration::from_secs(45);

pub async fn run(st: AppState, id: String, force: bool) -> Result<ContextCliDetail, AppError> {
    let mut view = detail::one(&st, &id, CLI).await?;
    let Some(key) = view.key() else { return Err(AppError::BadRequest("Hội thoại này chưa có phiên claude để đo.".into())) };
    if view.running() { return Ok(view.build(&st)); }
    let tid = id.clone();
    st.db.run(move |conn| crate::worktree::state::ensure_ready(conn, &tid)).await?;
    let entry = st.inspector.run(&key, force, || async {
        // Có thể đã chờ khá lâu: lượt chat vừa mở thì nhường, không đo.
        let tid = id.clone();
        if st.db.run(move |conn| has_active_run(conn, &tid)).await.unwrap_or(true) { return None; }
        Some(probe(&st, view.thread(), &key.native_id, &key.model).await)
    }).await;
    if entry.is_none() { view.set_running(); }
    // Dùng thẳng kết quả vừa có: `/compact` xen giữa có thể đã xóa cache.
    Ok(view.build_with(entry, false))
}

/// `stream-json` của lượt thường đổi thành một khối `json`, và chạy trên bản sao không lưu xuống đĩa.
fn tweak(args: &mut Vec<String>) {
    args.retain(|a| a != "--verbose" && a != "--include-partial-messages");
    if let Some(at) = args.iter().position(|a| a == "--output-format") { args[at + 1] = "json".into(); }
    args.extend(["--fork-session", "--no-session-persistence"].map(String::from));
}

async fn probe(st: &AppState, thread: &ThreadRow, native_id: &str, model: &str) -> Result<Measured, String> {
    let run_id = format!("ctx_{}", crate::auth::random_hex::<8>().map_err(|e| e.to_string())?);
    let spec = resume::spec(st, Target { thread, cli: CLI, native_id, model: model.into() }, "/context", run_id);
    let (mut cmd, _mcp) = resume::command(&st.config, &spec, tweak).map_err(|e| e.to_string())?;
    let out = output(&mut cmd, LIMIT).await?;
    match result(&String::from_utf8_lossy(&out.stdout)) {
        Some((text, false)) if out.status.success() => parse::parse(&text),
        Some((why, _)) => Err(format!("claude không đo được: {}", clip(&why))),
        None => Err(format!("claude không trả kết quả /context: {}", clip(&String::from_utf8_lossy(&out.stderr)))),
    }
}

/// Quá `limit` thì dừng cả nhóm tiến trình: claude còn mở các server MCP con.
async fn output(cmd: &mut Command, limit: Duration) -> Result<Output, String> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(unix)]
    unsafe { cmd.pre_exec(|| { libc::setsid(); Ok(()) }); }
    let child = cmd.spawn().map_err(|e| format!("Không chạy được claude: {e}"))?;
    let pid = child.id();
    let Ok(done) = tokio::time::timeout(limit, child.wait_with_output()).await else {
        if let Some(p) = pid { spawn_kill_group(p); }
        return Err(format!("claude đo quá {} giây nên đã dừng.", limit.as_secs()));
    };
    done.map_err(|e| format!("Không đọc được kết quả của claude: {e}"))
}

fn clip(s: &str) -> String { s.trim().chars().take(300).collect() }

/// `(nội dung, là lỗi)` từ một khối JSON, một mảng sự kiện, hoặc mỗi dòng một sự kiện.
fn result(stdout: &str) -> Option<(String, bool)> {
    let events = match serde_json::from_str::<Value>(stdout.trim()) {
        Ok(Value::Array(list)) => list,
        Ok(one) => vec![one],
        Err(_) => stdout.lines().filter_map(|l| serde_json::from_str(l).ok()).collect(),
    };
    let last = events.iter().rev().find(|v| v["type"] == "result")?;
    Some((last["result"].as_str()?.to_string(), last["is_error"] == true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_json_shape() {
        let ok = r#"{"type":"result","is_error":false,"result":"Context Usage"}"#;
        let want = Some(("Context Usage".to_string(), false));
        for raw in [ok.to_string(), format!("[{{\"type\":\"system\"}},{ok}]"), format!("cảnh báo\n{ok}\n")] { assert_eq!(result(&raw), want, "{raw}"); }
        assert_eq!(result(r#"{"type":"result","is_error":true,"result":"hỏng"}"#), Some(("hỏng".into(), true)));
        assert_eq!(result("không phải json"), None);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_hung_probe_is_killed_with_its_children() {
        let pid_file = std::env::temp_dir().join(format!("cascade_probe_{}", std::process::id()));
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(format!("sleep 30 & echo $! > {}; wait", pid_file.display()));
        let why = output(&mut cmd, Duration::from_secs(1)).await.unwrap_err();
        assert!(why.contains("quá 1 giây"), "{why}");
        let child: libc::pid_t = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
        let _ = std::fs::remove_file(&pid_file);
        tokio::time::sleep(Duration::from_millis(400)).await;
        // Tiến trình chết mà chưa ai nhặt vẫn còn tên trong /proc với trạng thái Z.
        let stat = std::fs::read_to_string(format!("/proc/{child}/stat")).unwrap_or_default();
        assert!(stat.is_empty() || stat.contains(") Z "), "tiến trình con còn sống: {stat}");
    }
}
