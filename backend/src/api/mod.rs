//! Axum HTTP router and health endpoint for Cascade.

pub mod workspace;
pub use workspace::{attachment_routes, storage_routes, workspace_crud, workspace_routes};
pub mod auth_routes;
pub mod chat_routes;
pub mod integrations;
pub mod quota_routes;
pub mod settings_routes;
pub mod static_files;
pub mod thread_actions;
pub mod thread_routes;
pub mod update_routes;

use crate::state::AppState;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/auth/me", get(auth_routes::me))
        .route("/api/auth/setup", post(auth_routes::setup))
        .route("/api/auth/login", post(auth_routes::login))
        .route("/api/auth/verify-totp", post(auth_routes::verify_totp))
        .route("/api/auth/logout", post(auth_routes::logout))
        .route("/api/auth/logout-all", post(auth_routes::logout_all))
        .route("/api/fs/dirs", get(workspace_routes::browse_dirs).post(workspace_routes::create_dir))
        .route("/api/workspaces", get(workspace_routes::list_workspaces).post(workspace_crud::create_workspace))
        .route("/api/workspaces/:id", axum::routing::patch(workspace_routes::update_workspace).delete(workspace_crud::delete_workspace))
        .route("/api/workspaces/:id/roles", get(workspace_routes::list_workspace_roles))
        .route("/api/skills", get(workspace_routes::list_skills))
        .route("/api/models", get(workspace_routes::get_models))
        .route("/api/models/refresh", post(workspace_routes::refresh_models))
        .route("/api/native-sessions", get(workspace_routes::list_native_sessions))
        .route("/api/storage/inventory", get(storage_routes::get_inventory))
        .route("/api/storage/preview", get(storage_routes::preview_conversation))
        .route("/api/storage/delete", post(storage_routes::delete_conversations))
        .route("/api/updates", get(update_routes::get_updates))
        .route("/api/updates/:cli/update", post(update_routes::update_cli))
        .route("/api/updates/:cli/rollback", post(update_routes::rollback_cli))
        .route("/api/slash-items", get(workspace_routes::list_slash_items))
        .route(
            "/api/settings/orchestrator",
            get(settings_routes::get_orchestrator).put(settings_routes::put_orchestrator),
        )
        .route(
            "/api/threads",
            get(thread_routes::list_threads).post(thread_routes::create_thread),
        )
        .route(
            "/api/threads/:id",
            get(thread_routes::get_thread)
                .patch(thread_actions::patch_thread)
                .delete(thread_actions::delete_thread),
        )
        .route("/api/threads/:id/messages", get(thread_actions::list_messages).post(chat_routes::send_message))
        .route("/api/threads/:id/stream", get(chat_routes::stream_events))
        .route("/api/threads/:id/stop", post(chat_routes::stop_run))
        .route("/api/threads/:id/rollover", post(chat_routes::rollover_thread))
        .route("/api/threads/:id/compact", post(crate::session::compact::compact_thread))
        .route("/api/threads/:id/attach-session", post(thread_actions::attach_session))
        .route("/api/threads/:id/revert", post(integrations::revert::revert_thread))
        .route("/api/threads/:id/merge", post(crate::worktree::api::merge_thread))
        .route("/api/threads/:id/crew", get(integrations::crew::get_crew))
        .route("/api/threads/:id/crew/propose", post(integrations::crew::propose))
        .route("/api/threads/:id/crew/approve", post(integrations::crew::approve))
        .route("/api/threads/:id/crew/messages", post(integrations::crew::post_message))
        .route("/api/threads/:id/crew/members/:name", post(integrations::crew::update_member))
        .route("/api/quota", get(quota_routes::get_quota))
        .route("/api/quota/refresh", post(quota_routes::refresh_quota))
        .route("/api/quota/usage", get(quota_routes::get_usage))
        .route("/api/attachments", post(attachment_routes::upload))
        .route("/api/attachments/:id", get(attachment_routes::download))
        .route(
            "/api/kanboard/tasks",
            get(integrations::kanboard::get_tasks).post(integrations::kanboard::create_task),
        )
        .route("/api/kanboard/tasks/:id", axum::routing::patch(integrations::kanboard::update_task))
        .route(
            "/api/kanboard/tasks/:id/comments",
            get(integrations::kanboard::get_comments).post(integrations::kanboard::add_comment),
        )
        .route("/api/kanboard/config", axum::routing::get(integrations::kanboard::get_config).put(integrations::kanboard::put_config))
        .route("/api/files/read", get(integrations::files::read_file))
        .route("/api/cli/auth", get(integrations::cli_auth_routes::get_status))
        .route("/api/cli/auth/codex/login", get(integrations::cli_auth_routes::get_codex_login).post(integrations::cli_auth_routes::post_codex_login))
        .route("/api/cli/auth/codex/login/cancel", post(integrations::cli_auth_routes::post_codex_cancel))
        .route("/api/cli/keys", get(integrations::cli_auth_routes::get_keys))
        .route("/api/cli/keys/claude", post(integrations::cli_auth_routes::post_claude_key).delete(integrations::cli_auth_routes::delete_claude_key))
        .route("/api/cli/keys/codex", post(integrations::cli_auth_routes::post_codex_key))
        .route("/api/mcp", get(crate::mcp::routes::get_mcp))
        .route("/api/mcp/custom", post(crate::mcp::routes::post_custom))
        .route("/api/mcp/custom/:id", axum::routing::delete(crate::mcp::routes::delete_custom))
        .route("/api/mcp/:id", post(crate::mcp::routes::post_mcp))
        .route("/api/mcp/:id/test", post(crate::mcp::routes::post_test))
        .route("/api/terminal", get(crate::terminal::routes::get_terminal))
        .route("/api/terminal/settings", post(crate::terminal::routes::post_settings))
        .route("/api/terminal/ticket", post(crate::terminal::routes::post_ticket))
        .route("/api/terminal/close", post(crate::terminal::routes::post_close))
        .route("/api/terminal/ws", get(crate::terminal::routes::ws_terminal))
        .route("/api/kit/status", get(integrations::kit_routes::get_status))
        .route("/api/kit/update", post(integrations::kit_routes::post_update))
        .route("/api/kit/commit", post(integrations::kit_routes::post_commit))
        .route("/api/kit/library", get(integrations::kit_routes::get_library))
        .route("/api/kit/projects", get(integrations::kit_routes::get_projects))
        .route("/api/kit/projects/sync", post(integrations::kit_routes::post_sync))
        .route("/api/files/raw", get(integrations::files::read_raw))
        .route("/api/files/search", get(integrations::overview::search_files))
        .route("/api/git/branch", get(integrations::overview::branch::get_branch))
        .route("/api/git/diff", get(integrations::overview::diff::get_diff))
        .route("/api/overview", get(integrations::overview::get_overview))
        .route("/api/stitch/config", get(integrations::stitch::get_config).put(integrations::stitch::put_config))
        .route("/api/stitch/projects", get(integrations::stitch::list_projects))
        .route("/api/stitch/screens", get(integrations::stitch::list_screens))
        .route("/api/stitch/asset", get(integrations::stitch::proxy::asset))
        .route("/api/stitch/file", get(integrations::stitch::proxy::file))
        .route("/api/stitch/link", axum::routing::put(integrations::stitch::put_link))
        .route("/internal/delegate", post(integrations::delegate::delegate_cli))
        .route("/internal/cli_budget", post(integrations::cli_budget::cli_budget))
        .route("/internal/sessions/current", get(crate::session::current::current_session))
        .route("/internal/sessions/report", post(crate::session::report::report_session))
        .route("/internal/question", post(integrations::question_api::emit_question))
        .route("/internal/threads/ensure-lead", post(integrations::init_project::ensure_lead))
        .layer(DefaultBodyLimit::max(12 * 1024 * 1024))
        .fallback(static_files::serve_spa)
        .with_state(state)
}

async fn health(State(st): State<AppState>) -> (StatusCode, Json<Value>) {
    let db_ok = st.db.ping_sync().is_ok();
    let status = if db_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        status,
        Json(json!({
            "ok": db_ok,
            "db": if db_ok { "ready" } else { "error" },
            "bwrap_ready": st.bwrap_ready,
            "version": env!("CARGO_PKG_VERSION"), "workspace_root": st.config.workspace_root,
        })),
    )
}
