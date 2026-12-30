//! Máy trạng thái vòng lặp `Dev ↔ QC` và các hành động của PO.
use super::write::{save, SessionState};
use super::{plan_lock, FactorySnapshot, FactoryStep};
use crate::error::AppError;
use rusqlite::Connection;

pub const STAGES: [&str; 4] = ["plan", "dev", "qc", "deliver"];
pub const STATUSES: [&str; 6] = ["pending", "running", "done", "failed", "interrupted", "cancelled"];
pub const PERMISSIONS: [&str; 3] = ["read_only", "verify", "write"];

fn conflict<T>(msg: &str) -> Result<T, AppError> { Err(AppError::Conflict(msg.into())) }

pub fn is_terminal(status: &str) -> bool { !matches!(status, "pending" | "running") }

/// Vòng cho bước mới: chạy lại Dev sau khi QC của vòng này còn lỗi thì sang vòng kế.
pub fn next_round(snap: &FactorySnapshot, stage: &str) -> i64 {
    let failed = snap.steps.iter().any(|s| s.stage == "qc" && s.round_no == snap.round && s.defects > 0);
    snap.round + i64::from(stage == "dev" && failed)
}

/// Kiểm trước khi ghi một bước; `old` là bước đang có (nếu cập nhật).
pub fn guard(snap: &FactorySnapshot, old: Option<&FactoryStep>, stage: &str, round: i64, status: &str) -> Result<(), AppError> {
    if matches!(snap.status.as_str(), "done" | "cancelled") {
        return conflict("Phiên Factory đã đóng.");
    }
    if snap.status == "proposed" && !(stage == "plan" || status == "pending") {
        return conflict("Kế hoạch chưa được PO duyệt.");
    }
    if old.is_some_and(|o| is_terminal(&o.status) && o.status != status) {
        return conflict("Bước đã kết thúc, hãy tạo bước mới.");
    }
    if round > snap.max_rounds {
        return conflict("Đã hết số vòng cho phép, cần PO bấm thêm vòng.");
    }
    if status != "running" || old.is_some_and(|o| o.status == "running") {
        return Ok(());
    }
    if snap.status == "waiting_po" {
        return conflict("Dây chuyền đang chờ PO quyết định.");
    }
    if stage == "qc" {
        // Bước dev mới nhất của mỗi vai trong vòng phải xong; bước lỗi đã được làm lại thì bỏ qua.
        let devs = || snap.steps.iter().filter(|s| s.stage == "dev" && s.round_no == round);
        if devs().any(|d| d.status != "done" && !devs().any(|n| n.role == d.role && n.seq > d.seq)) {
            return conflict("Cần hoàn tất mọi worker Dev trước khi bắt đầu QC.");
        }
    }
    Ok(())
}

/// Sau khi một bước QC vừa kết thúc còn lỗi: hết vòng hoặc lỗi lặp y hệt thì dừng chờ PO.
pub fn after_qc(conn: &Connection, snap: &FactorySnapshot, qc: &FactoryStep, now: i64) -> Result<(), AppError> {
    if snap.status != "active" || qc.defects == 0 {
        return Ok(());
    }
    let signature = qc.summary.trim();
    let repeated = !signature.is_empty() && snap.steps.iter().any(|s| {
        s.stage == "qc" && s.round_no == qc.round_no - 1 && s.defects > 0 && s.summary.trim() == signature
    });
    let stop_reason = if qc.round_no >= snap.max_rounds { None } else if repeated { Some("repeated_defects") } else { return Ok(()) };
    let next = SessionState { status: "active", gate: Some("round_limit"), stop_reason, max_rounds: snap.max_rounds };
    save(conn, &snap.session_id, next, now)
}

/// Hành động của PO trên Dock.
pub fn act(conn: &Connection, snap: &FactorySnapshot, action: &str, now: i64) -> Result<(), AppError> {
    let open = matches!(snap.status.as_str(), "active" | "waiting_po");
    let limit = snap.gate.as_deref() == Some("round_limit");
    let max = snap.max_rounds;
    let to = |status, stop_reason, max_rounds| SessionState { status, gate: None, stop_reason, max_rounds };
    let accepted = snap.stop_reason.as_deref().filter(|r| *r == "accepted_with_defects");
    let next = match action {
        "approve" if snap.status == "proposed" => to("active", None, max),
        "extend" if open && limit => to("active", None, max + 1),
        // Chấp nhận kèm lỗi ở cổng hết vòng vẫn đi qua tầng Deliver.
        "accept" if open && limit => to("active", Some("accepted_with_defects"), max),
        "deliver" if open && snap.gate.as_deref() == Some("pre_commit") => to("active", accepted, max),
        "accept" if open => to("done", Some("accepted"), max),
        "abort" if open || snap.status == "proposed" => to("cancelled", Some("aborted_by_po"), max),
        "done" if open => to("done", accepted, max),
        "approve" | "extend" | "accept" | "abort" | "done" | "deliver" => {
            return conflict("Phiên Factory không ở trạng thái cho phép thao tác này.");
        }
        _ => return Err(AppError::BadRequest("action phải là approve, extend, accept, abort, deliver hoặc done.".into())),
    };
    if action == "approve" { plan_lock::lock(conn, snap, now)?; }
    if action == "deliver" || (action == "accept" && limit) { plan_lock::approve_delivery(conn, snap, now)?; }
    save(conn, &snap.session_id, next, now)
}
