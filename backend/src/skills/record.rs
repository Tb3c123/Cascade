//! Lưu skill vừa thấy vào `message_skills` rồi phát `skill_used`; skill đã ghi thì không phát lại.
use super::live::{assigned, SkillHit};
use crate::auth::unix_now;
use crate::db::{skill_repo::{self, MessageSkill}, thread_repo::ThreadRow, Db};
use crate::runner::stream::RunChannel;
use crate::state::AppState;
use serde_json::json;

/// Tin trả lời (và worker, nếu có) mà skill thuộc về.
#[derive(Clone, Copy)]
pub struct Owner<'a> { pub run_id: &'a str, pub message_id: &'a str, pub worker_id: Option<&'a str> }

pub async fn save(db: &Db, ch: Option<&RunChannel>, owner: Owner<'_>, kind: &str, hit: &SkillHit) {
    if owner.message_id.is_empty() { return; }
    let row = MessageSkill {
        message_id: owner.message_id.into(), worker_id: owner.worker_id.map(Into::into), slug: hit.slug.clone(),
        source: hit.source.into(), plugin_id: hit.plugin_id.clone(), kind: kind.into(), at: unix_now(),
    };
    let saved = row.clone();
    match db.run(move |conn| skill_repo::insert(conn, &saved)).await {
        Ok(true) => if let Some(c) = ch { c.emit("skill_used", json!(row), owner.run_id); },
        Ok(false) => {}
        Err(e) => tracing::warn!("Không ghi được skill đã dùng: {e}"),
    }
}

/// Ghi `assigned` cho skill gắn ở chat. Lượt từ máy khác không được cấp skill nên không ghi.
pub async fn save_assigned(st: &AppState, ch: Option<&RunChannel>, owner: Owner<'_>, cli: &str, thread: &ThreadRow) {
    if thread.is_remote_run { return; }
    for hit in assigned(&st.config, cli, &thread.skills) { save(&st.db, ch, owner, "assigned", &hit).await; }
}
