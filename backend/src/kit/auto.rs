//! Tự cập nhật kit ngầm: 60 giây sau khi khởi động rồi mỗi 6 giờ. Kiểm tra lúc nào cũng được,
//! nhưng chỉ kéo bản mới và đồng bộ luật khi không còn lượt nào đang chạy. SHA chỉ ghi vào log máy chủ.

use super::state::{self, KitUpdate};
use super::{actions, projects, status};
use crate::auth::unix_now;
use crate::db::cli_session_repo;
use crate::error::AppError;
use crate::state::AppState;
use serde::Serialize;
use std::path::Path;
use std::time::Duration;
use tokio::time::MissedTickBehavior;

const FIRST_DELAY: Duration = Duration::from_secs(60);
const EVERY: Duration = Duration::from_secs(6 * 3600);

#[derive(Serialize, Debug)]
pub struct Checked {
    #[serde(flatten)]
    pub status: KitUpdate,
    pub updated: bool,
    pub files: usize,
}

pub fn spawn_updater(st: AppState) {
    tokio::spawn(async move {
        tokio::time::sleep(FIRST_DELAY).await;
        let mut tick = tokio::time::interval(EVERY);
        tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tick.tick().await;
            if state::load(&st.config).auto {
                check_now(&st).await;
            }
        }
    });
}

fn unchanged(status: KitUpdate) -> Checked { Checked { status, updated: false, files: 0 } }

/// Không chờ nếu đang có lượt kiểm tra khác. Chạy trong task riêng để trình duyệt ngắt giữa chừng
/// không hủy `git merge` đang dở.
pub async fn check_now(st: &AppState) -> Checked {
    let Ok(guard) = actions::WRITE.try_lock() else {
        return unchanged(KitUpdate { state: "checking".into(), ..state::load(&st.config) });
    };
    let app = st.clone();
    let task = tokio::spawn(async move {
        let _guard = guard;
        perform(&app).await
    });
    task.await.unwrap_or_else(|e| {
        tracing::error!("Lượt kiểm tra kit bị hỏng: {e}");
        let mut s = state::load(&st.config);
        s.set("error", "Không kiểm tra được bản mới.");
        unchanged(s)
    })
}

fn save(st: &AppState, next: KitUpdate) -> KitUpdate {
    // Giữ nguyên công tắc `auto`: người dùng có thể vừa đổi trong lúc đang kiểm tra.
    state::modify(&st.config, |s| *s = KitUpdate { auto: s.auto, ..next.clone() }).unwrap_or_else(|e| {
        tracing::error!("Không lưu được trạng thái kit: {e}");
        next
    })
}

async fn perform(st: &AppState) -> Checked {
    let mut u = save(st, KitUpdate { state: "checking".into(), ..state::load(&st.config) });
    let files = evaluate(st, &mut u).await;
    u.checked_at = Some(unix_now());
    Checked { status: save(st, u), updated: files.is_some(), files: files.unwrap_or(0) }
}

/// Điền kết quả vào `u`; trả số tệp mới nếu đã kéo.
async fn evaluate(st: &AppState, u: &mut KitUpdate) -> Option<usize> {
    let cfg = &st.config;
    u.conflict_files = 0;
    if !cfg.shared_dir.is_dir() {
        u.set("error", "Không thấy thư mục kit.");
        return None;
    }
    let s = match status(cfg, true).await {
        Ok(s) => s,
        Err(AppError::NotFound(why)) => {
            tracing::info!("kit: {why}");
            u.set("local_only", "Kit chỉ có trên máy này.");
            return None;
        }
        Err(e) => {
            tracing::warn!("kit: không đọc được trạng thái: {e}");
            u.set("error", "Không kiểm tra được bản mới.");
            return None;
        }
    };
    if let Some(e) = &s.fetch_error {
        tracing::warn!("kit: fetch lỗi: {e}");
        u.set("offline", "Không kết nối được nguồn cập nhật.");
    } else if s.remote.is_empty() || s.upstream.is_none() {
        u.set("local_only", "Kit chỉ có trên máy này.");
    } else if s.ahead > 0 && s.behind > 0 {
        u.set("diverged", "Kit trên máy và bản mới đã rẽ nhánh. Cascade giữ nguyên, cần xử lý tay.");
    } else if s.behind == 0 {
        u.set("ok", "Đang dùng bản mới nhất.");
        if u.sync_error.is_some() && idle(st).await {
            sync(st, u).await;
        }
    } else {
        let clash = actions::clashes(&s);
        if !clash.is_empty() {
            tracing::warn!("kit: tệp sửa trên máy trùng bản mới: {}", clash.join(", "));
            u.conflict_files = clash.len();
            u.set("local_edits", "Có tệp sửa trên máy trùng với bản mới. Cascade giữ nguyên phần sửa.");
        } else if !actions::managed(cfg, &s) {
            u.set("ok", "Có bản mới. Kit này nằm trong repo dùng chung nên Cascade không tự cập nhật.");
        } else if !idle(st).await {
            u.set("waiting_idle", "Có bản mới, chờ hết lượt đang chạy.");
        } else if let Err(e) = actions::fast_forward(cfg, Path::new(&s.repo_dir)).await {
            tracing::warn!("kit: merge lỗi: {e}");
            u.set("error", "Không cập nhật được kit, bản đang dùng được giữ nguyên.");
        } else {
            let to = super::git(cfg, Path::new(&s.repo_dir), &["rev-parse", "--short", "HEAD"], 10).await.unwrap_or_default();
            tracing::info!("kit: đã cập nhật {} -> {to}", s.head);
            u.set("ok", "Đã cập nhật bản mới.");
            u.updated_at = Some(unix_now());
            sync(st, u).await;
            return Some(s.incoming_files.len());
        }
    }
    None
}

async fn idle(st: &AppState) -> bool {
    !st.runs.any_active() && st.db.run(cli_session_repo::active_run_thread_ids).await.is_ok_and(|t| t.is_empty())
}

async fn sync(st: &AppState, u: &mut KitUpdate) {
    u.sync_error = projects::projects(&st.config, true).await.err().map(|e| {
        tracing::warn!("kit: đồng bộ dự án lỗi: {e}");
        "Không đồng bộ được luật sang các dự án.".into()
    });
}
