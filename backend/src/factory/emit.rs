//! Phát ảnh chụp factory lên SSE; luôn gọi sau khi DB đã ghi xong.
use super::{repo, FactorySnapshot};
use crate::state::AppState;
use serde_json::{json, Value};

pub fn publish(st: &AppState, snap: &FactorySnapshot) {
    st.runs.emit_to_thread(&snap.thread_id, "factory", json!(snap));
}

/// Gộp ảnh chụp vào `run_snapshot` để nối lại SSE/F5 không mất trạng thái.
pub async fn attach(st: &AppState, thread_id: &str, data: &mut Value) {
    let tid = thread_id.to_string();
    match st.db.run(move |conn| repo::get_latest(conn, &tid)).await {
        Ok(Some(snap)) => data["factory"] = json!(snap),
        Ok(None) => {}
        Err(e) => tracing::warn!("Không đọc được phiên Factory cho SSE: {e}"),
    }
}
