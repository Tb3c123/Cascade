//! Kiểu dữ liệu của lịch chạy, lịch sử chạy và yêu cầu tạo/sửa.
use rusqlite::Row;
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Debug, Serialize)]
pub struct ScheduleRow {
    pub id: String,
    pub title: String,
    pub workspace_id: Option<String>,
    pub thread_id: Option<String>,
    pub thread_mode: String,
    pub cli: String,
    pub tier: String,
    pub execution_mode: String,
    pub prompt: String,
    /// Khác rỗng: đến giờ thì tạo Issue trong phòng nhóm này.
    pub room_id: String,
    pub agent_id: String,
    pub cron_expr: Option<String>,
    pub run_once_at: Option<i64>,
    pub enabled: bool,
    pub next_run_at: Option<i64>,
    pub last_run_at: Option<i64>,
    /// `running` | `success` | `failed` | `cancelled` | `skipped`
    pub last_status: Option<String>,
    pub last_thread_id: Option<String>,
    pub last_error: Option<String>,
    pub fail_streak: i64,
    pub max_runs: Option<i64>,
    pub run_count: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

impl ScheduleRow {
    pub fn blank(id: String, now: i64) -> Self {
        Self {
            id, title: String::new(), workspace_id: None, thread_id: None, thread_mode: "new".into(),
            cli: "auto".into(), tier: "balanced".into(), execution_mode: "auto".into(), prompt: String::new(),
            room_id: String::new(), agent_id: String::new(),
            cron_expr: None, run_once_at: None, enabled: true, next_run_at: None, last_run_at: None,
            last_status: None, last_thread_id: None, last_error: None, fail_streak: 0, max_runs: None,
            run_count: 0, created_at: now, updated_at: now,
        }
    }

    pub fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get("id")?, title: r.get("title")?, workspace_id: r.get("workspace_id")?,
            thread_id: r.get("thread_id")?, thread_mode: r.get("thread_mode")?, cli: r.get("cli")?,
            tier: r.get("tier")?, execution_mode: r.get("execution_mode")?, prompt: r.get("prompt")?,
            room_id: r.get("room_id")?, agent_id: r.get("agent_id")?,
            cron_expr: r.get("cron_expr")?, run_once_at: r.get("run_once_at")?, enabled: r.get("enabled")?,
            next_run_at: r.get("next_run_at")?, last_run_at: r.get("last_run_at")?,
            last_status: r.get("last_status")?, last_thread_id: r.get("last_thread_id")?,
            last_error: r.get("last_error")?, fail_streak: r.get("fail_streak")?, max_runs: r.get("max_runs")?,
            run_count: r.get("run_count")?, created_at: r.get("created_at")?, updated_at: r.get("updated_at")?,
        })
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct RunRow {
    pub id: String,
    pub schedule_id: String,
    pub thread_id: Option<String>,
    pub status: String,
    pub error: Option<String>,
    pub summary: String,
    pub started_at: i64,
    pub finished_at: Option<i64>,
}

/// Dùng cho cả tạo mới lẫn sửa. Cột cho phép rỗng: thiếu trường = giữ nguyên, `null` = xóa giá trị.
#[derive(Clone, Default, Deserialize)]
pub struct SchedulePatch {
    pub title: Option<String>,
    pub prompt: Option<String>,
    pub cli: Option<String>,
    pub tier: Option<String>,
    pub execution_mode: Option<String>,
    pub thread_mode: Option<String>,
    pub room_id: Option<String>,
    pub agent_id: Option<String>,
    pub enabled: Option<bool>,
    #[serde(default, deserialize_with = "nullable")]
    pub workspace_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub thread_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub cron_expr: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub run_once_at: Option<Option<i64>>,
    #[serde(default, deserialize_with = "nullable")]
    pub max_runs: Option<Option<i64>>,
}

fn nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}
