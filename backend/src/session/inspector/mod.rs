//! Bảng ngữ cảnh của một chat: 3 CLI đang chiếm bao nhiêu, gồm những gì, khi nào thì tự làm mới.
//! `GET context-detail` chỉ đọc DB và tệp, không bao giờ chạy CLI. `POST .../measure` chạy `/context` của claude (0 token).

pub mod attached;
pub mod cache;
mod compacted;
mod detail;
pub mod estimate;
mod measure;
mod merge;
pub mod parse;
pub mod routes;

use serde::Serialize;

/// Một MCP hoặc skill (hay nhóm công cụ chờ nạp).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Item {
    /// Mã để ghép với tên CLI báo; không gửi ra ngoài.
    #[serde(skip)]
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Chỉ để đếm: skill và MCP của plugin đã nằm trong nhóm của chúng.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PluginItem { pub id: String, pub name: String, pub skills_count: usize, pub mcp_count: usize }

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MemoryItem {
    pub name: String,
    pub path: String,
    /// CLI tự nạp khi mở phiên.
    pub loaded: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Groups {
    pub mcp: Vec<Item>,
    pub skills: Vec<Item>,
    pub plugins: Vec<PluginItem>,
    pub memory: Vec<MemoryItem>,
    /// Phần CLI để ngoài ngữ cảnh, chỉ nạp khi cần.
    pub deferred: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Category {
    pub kind: String,
    pub label: String,
    pub tokens: Option<i64>,
    /// % của cửa sổ.
    pub pct: Option<f64>,
    /// `false`: phần đệm và phần trống, không tính vào đã dùng.
    pub counts: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Breakdown {
    /// `measured` | `estimated`
    pub source: &'static str,
    pub measured_at: Option<i64>,
    pub total: i64,
    /// Phần nền ước lượng vượt tổng đo được nên đã co theo tỷ lệ.
    pub scaled: bool,
    pub categories: Vec<Category>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Rotate {
    pub setting: u64,
    /// 0 = phiên này không tự làm mới (gắn tay, hoặc đã tắt bằng `CASCADE_ROTATE=0`).
    pub limit: i64,
    pub remaining: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ContextCliDetail {
    pub cli: String,
    pub has_session: bool,
    pub native_id: Option<String>,
    pub model: Option<String>,
    pub turn_count: i64,
    /// `idle` | `running` | `measuring` | `no_session`
    pub state: &'static str,
    pub used: Option<i64>,
    pub window: i64,
    /// `model` (theo tên) | `inferred` (đọc quá 200K) | `session` (codex tự ghi) | `measured`
    pub window_source: &'static str,
    pub rotate: Rotate,
    pub last_compacted_at: Option<i64>,
    /// Số thứ tự chặng gần nhất của CLI này trong chat.
    pub segment: Option<i64>,
    pub compact_supported: bool,
    pub compact_reason: Option<&'static str>,
    pub breakdown: Option<Breakdown>,
    pub groups: Groups,
    pub note: Option<String>,
}

/// % của cửa sổ, một chữ số thập phân.
fn pct(tokens: i64, window: i64) -> Option<f64> {
    (window > 0).then(|| (tokens as f64 * 1000.0 / window as f64).round() / 10.0)
}
