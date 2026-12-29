//! Kiểu dữ liệu trả về cho API Teams Room.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub workspace_id: Option<String>,
    pub host_name: String,
    /// Bị ẩn (None) khi người gọi không phải Host.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invite_code: Option<String>,
    pub invite_expires_at: i64,
    pub created_at: i64,
    /// Git Target: nơi các máy đẩy mã sau khi làm xong.
    pub git_repo_url: String,
    pub git_base_branch: String,
    /// `branch` | `pr` | `local`.
    pub git_push_mode: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Channel {
    pub id: String,
    pub room_id: String,
    pub name: String,
    pub description: String,
    pub created_at: i64,
    /// `None` = kênh đang mở.
    pub archived_at: Option<i64>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Member {
    pub id: String,
    pub room_id: String,
    pub display_name: String,
    pub device_label: String,
    pub role: String,
    pub joined_at: i64,
    pub last_seen_at: i64,
    /// Người dùng tự chọn: `online` | `away` | `busy`.
    pub presence: String,
    /// `manual` | `away_plan` | `paused`. Host chỉ hiển thị.
    pub ai_mode: String,
    /// Nhịp tim gần nhất của máy chạy AI (không phụ thuộc tab trình duyệt).
    pub runtime_seen_at: Option<i64>,
    /// Trạng thái hiển thị, tính lúc trả API: `presence` hoặc `offline`.
    pub status: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Message {
    pub id: String,
    pub room_id: String,
    pub channel_id: String,
    pub member_id: String,
    pub sender_name: String,
    pub device_label: String,
    pub body: String,
    pub report_url: String,
    pub branch: String,
    pub created_at: i64,
    /// Rỗng = tin trong kênh; khác rỗng = bình luận của Issue.
    pub issue_id: String,
    /// `chat` = người gửi, `ai` = AI gửi, `comment` = bình luận Issue. Chỉ để hiển thị.
    pub kind: String,
    /// Số thứ tự tăng dần trong phòng, do kho cấp khi ghi.
    pub seq: i64,
    /// Khác rỗng = `@ping` đích danh một máy.
    pub target_member_id: String,
    pub reply_to_id: String,
    /// Đích của `@ping`: rỗng, `human` (nhắn người) hoặc `ai` (giao AI làm).
    pub target_kind: String,
    /// Người gửi tin gốc, kho tự suy từ `reply_to_id`. Chỉ để hiển thị, không cấp quyền.
    pub reply_to_member_id: String,
    /// Rỗng, hoặc `sent` | `acked` | `working` | `replied`.
    pub ping_status: String,
    pub commit_sha: String,
    /// Rỗng, hoặc `plan_ready` | `limit` | `stopped`.
    pub hold: String,
    /// Ảnh gắn kèm tin; byte tải riêng qua API đính kèm.
    #[serde(default)]
    pub attachments: Vec<AttachmentMeta>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AttachmentMeta {
    pub id: String,
    pub media_type: String,
    pub size_bytes: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JoinedRoom {
    #[serde(default)]
    pub id: String,
    pub host_url: String,
    pub room_id: String,
    pub room_name: String,
    pub member_id: String,
    pub peer_token: String,
    pub display_name: String,
    pub device_label: String,
    #[serde(default)]
    pub local_workspace_id: Option<String>,
    #[serde(default)]
    pub joined_at: i64,
}
