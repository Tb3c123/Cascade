//! Vòng đời phiên CLI gốc của một thread: tên hội thoại, khối ngữ cảnh, lưu mã và kiểm tra còn tồn tại.

pub mod bridge;
pub mod compact;
pub mod context_size;
pub mod current;
pub mod forward;
pub mod gate;
pub mod header;
pub mod inspector;
pub mod legacy;
pub mod locks;
pub mod resume;
pub mod rotate;
pub mod store;
pub mod report;
pub mod title;
pub mod visible;

use crate::api::settings_routes;
use crate::state::AppState;
use axum::routing::{get, patch, post};
use axum::Router;

/// Route về ngữ cảnh phiên của chat.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/threads/:id/compact", post(compact::compact_thread))
        .route("/api/threads/:id/context-detail", get(inspector::routes::get_detail))
        .route("/api/threads/:id/context-detail/measure", post(inspector::routes::post_measure))
        .route("/api/settings/context-threshold", patch(settings_routes::patch_context_threshold))
}
