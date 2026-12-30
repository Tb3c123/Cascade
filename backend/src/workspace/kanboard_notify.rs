//! Bình luận Kanboard chạy nền: Kanboard chậm hay lỗi không được làm hỏng thao tác của PO.
use super::kanboard::{add_comment, KanboardConfig};
use crate::config::AppConfig;
use std::sync::Arc;

pub fn spawn_kb_comment(config: Arc<AppConfig>, task_id: i64, content: String) {
    tokio::spawn(async move {
        if KanboardConfig::load(&config).is_configured() {
            if let Err(err) = add_comment(&config, task_id, &content).await {
                tracing::warn!(task_id, "Không ghi được bình luận Kanboard: {err}");
            }
        }
    });
}
