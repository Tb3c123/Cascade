//! Tạo lượt Agent cho một Issue: dùng chung cho nút chạy, `@mention` và lịch chạy.
use super::super::input::new_id;
use super::{launch, publish_issue, publish_run, watch};
use crate::auth::{sha256_hex, unix_now};
use crate::db::rooms::work::{self, agents, peer, runs, runs::Run};
use crate::db::rooms::{self, err, members};
use crate::error::AppError;
use crate::state::AppState;
use rusqlite::params;

/// Agent của Host chạy ngay; Agent của máy khác chỉ xếp hàng chờ chủ Agent duyệt.
/// `agent_id` rỗng thì lấy Agent phụ trách Issue; `note` là ghi chú bổ sung.
pub(crate) async fn dispatch(st: &AppState, room_id: &str, issue_id: &str, agent_id: &str, requested_by: &str, note: &str) -> Result<Run, AppError> {
    let (rid, iid, wanted, extra) = (room_id.to_string(), issue_id.to_string(), agent_id.to_string(), note.to_string());
    let (job, host_id) = st
        .db
        .run(move |c| {
            let issue = work::get(c, &rid, &iid)?;
            issue.reject_project()?;
            let agent_id = if wanted.is_empty() { issue.assignee_agent_id.clone() } else { wanted };
            if agent_id.is_empty() {
                return Err(AppError::BadRequest("Hãy chọn Agent để giao việc.".into()));
            }
            let agent = agents::get(c, &rid, &agent_id)?;
            if !agent.enabled {
                return Err(AppError::BadRequest("Agent này đang tắt.".into()));
            }
            let local = agents::local(c, &agent_id)?;
            let comments = rooms::messages::comments(c, &rid, &iid)?;
            let host = members::find_host(c, &rid)?.ok_or_else(|| AppError::NotFound("Không tìm thấy phòng.".into()))?;
            let external = issue.external_content || comments.iter().any(|m| m.member_id != host.id);
            let room = rooms::get_room(c, &rid)?;
            Ok((launch::Job { room, issue, agent, local, comments, note: extra, external }, host.id))
        })
        .await?;
    let now = unix_now();
    let remote = job.agent.owner_member_id != host_id;
    let mut run = Run {
        id: new_id("tr")?, issue_id: issue_id.into(), room_id: room_id.into(), agent_id: job.agent.id.clone(),
        requested_by: requested_by.into(), status: if remote { "queued" } else { "running" }.into(),
        progress_json: "[]".into(), created_at: now, started_at: (!remote).then_some(now),
        ..Run::default()
    };
    // Giữ chỗ trước khi tạo thread để hai lần bấm không sinh hai phiên.
    let claim = run.clone();
    let queued = remote.then(|| {
        let text = peer::with_note(&job.issue.description, &job.note);
        (peer::issue_content_hash(&job.issue.title, &text, &job.issue.branch), job.note.clone())
    });
    st.db
        .run(move |c| {
            runs::insert_exclusive(c, &claim)?;
            if let Some((hash, note)) = queued {
                peer::set_hash(c, &claim.id, &hash, &note)?;
            }
            Ok(())
        })
        .await?;
    if remote {
        publish_run(st, &run);
        return Ok(run);
    }
    let (thread, prompt) = match launch::prepare(st, &job).await {
        Ok(v) => v,
        Err(e) => {
            let id = run.id.clone();
            st.db.run(move |c| runs::delete(c, &id)).await?;
            return Err(e);
        }
    };
    run.thread_id = thread.id;
    run.branch = thread.worktree_branch.unwrap_or_default();
    let (row, hash, agent) = (run.clone(), sha256_hex(&prompt), job.agent);
    let issue = st
        .db
        .run(move |c| {
            runs::save(c, &row)?;
            c.execute(
                "INSERT INTO team_local_runs (run_id, room_ref, thread_id, content_hash, approved_at, agent_id) VALUES (?1,?2,?3,?4,?5,?6)",
                params![row.id, row.room_id, row.thread_id, hash, now, agent.id],
            )
            .map_err(err)?;
            let mut issue = work::get(c, &row.room_id, &row.issue_id)?;
            issue.status = "in_progress".into();
            issue.assignee_agent_id = agent.id;
            issue.assignee_label = agent.name;
            issue.updated_at = now;
            work::update(c, &issue)?;
            Ok(issue)
        })
        .await?;
    publish_issue(st, &issue);
    publish_run(st, &run);
    tokio::spawn(watch::drive(st.clone(), run.clone(), prompt));
    Ok(run)
}
