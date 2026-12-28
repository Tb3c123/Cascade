//! Teams v2: Git Target của phòng, kênh chat đa máy (`seq`, `@ping`/rep) và hộp ping cục bộ.
use super::columns::ensure_column;
use crate::error::AppError;
use rusqlite::Connection;

const COLUMNS: &[(&str, &str, &str)] = &[
    ("team_rooms", "git_repo_url", "TEXT NOT NULL DEFAULT ''"),
    ("team_rooms", "git_base_branch", "TEXT NOT NULL DEFAULT 'main'"),
    ("team_rooms", "git_push_mode", "TEXT NOT NULL DEFAULT 'branch'"),
    ("team_messages", "seq", "INTEGER NOT NULL DEFAULT 0"),
    ("team_messages", "target_member_id", "TEXT NOT NULL DEFAULT ''"),
    ("team_messages", "reply_to_id", "TEXT NOT NULL DEFAULT ''"),
    ("team_messages", "ping_status", "TEXT NOT NULL DEFAULT ''"),
    ("team_messages", "commit_sha", "TEXT NOT NULL DEFAULT ''"),
    ("team_joined_rooms", "last_seen_seq", "INTEGER NOT NULL DEFAULT 0"),
    // Lượt tự nhận (không có Agent): mã thành viên được phép báo tiến độ và chốt.
    ("team_issue_runs", "claimed_by", "TEXT NOT NULL DEFAULT ''"),
    // Nhiều kênh: mô tả, lưu trữ (NULL = đang mở) và kênh nhận kết quả của Issue.
    ("team_channels", "description", "TEXT NOT NULL DEFAULT ''"),
    ("team_channels", "archived_at", "INTEGER"),
    ("team_issues", "channel_id", "TEXT NOT NULL DEFAULT ''"),
    // Người hay AI: đích của `@ping` (`""` | `human` | `ai`). Cột `kind` đã có từ v2 (`chat` | `comment` | `ai`).
    ("team_messages", "target_kind", "TEXT NOT NULL DEFAULT ''"),
    // Chỉ báo chuông cho tin sau mốc này; NULL tới lần kéo đầu nên tin cũ lúc vào phòng không báo.
    ("team_joined_rooms", "notify_from_seq", "INTEGER"),
];

const DDL: &str = "
CREATE TABLE IF NOT EXISTS team_peer_pings (
  msg_id TEXT PRIMARY KEY, joined_room_id TEXT NOT NULL, room_id TEXT NOT NULL, room_name TEXT NOT NULL,
  host_url TEXT NOT NULL, seq INTEGER NOT NULL, sender_name TEXT NOT NULL, device_label TEXT NOT NULL,
  body TEXT NOT NULL, ping_status TEXT NOT NULL DEFAULT 'acked', created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS team_messages_seq ON team_messages(room_id, seq);
";

/// Đánh số tin cũ theo thứ tự ghi, riêng từng phòng.
const BACKFILL: &str = "
UPDATE team_messages SET seq = x.n
FROM (SELECT rowid AS r, ROW_NUMBER() OVER (PARTITION BY room_id ORDER BY rowid) AS n FROM team_messages) AS x
WHERE team_messages.rowid = x.r AND team_messages.seq = 0";

pub fn init(conn: &Connection) -> Result<(), AppError> {
    for (table, column, ty) in COLUMNS {
        ensure_column(conn, table, column, ty)?;
    }
    let err = |e: rusqlite::Error| AppError::Internal(format!("di trú chat phòng nhóm: {e}"));
    conn.execute_batch(DDL).map_err(err)?;
    conn.execute_batch(BACKFILL).map_err(err)
}
