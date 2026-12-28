//! Plugin ngoài từ GitHub: clone cô lập, ghim SHA, chép Skill. MCP chỉ gắn sau khi duyệt theo hash.

pub mod clone;
pub mod install;
pub mod manifest;
mod manifest_mcp;
pub mod mcp;
mod mcp_api;
mod mcp_build;
mod mcp_def;
mod mcp_vars;
pub mod repo_url;
pub mod routes;
pub mod skills;
pub mod staging;
pub mod store;
pub mod tree;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_git;

use serde::{Deserialize, Serialize};

/// Một tệp thường trong commit (đã qua kiểm đường dẫn).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FileRec {
    pub path: String,
    pub oid: String,
    #[serde(default)]
    pub exec: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PluginSkill {
    /// Khóa ổn định trong repo (tên thư mục), dùng cho `slugs` và diff khi cập nhật.
    pub name: String,
    pub slug: String,
    /// Thư mục tính từ gốc repo; rỗng là gốc.
    pub dir: String,
    pub description: String,
    pub digest: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct McpPreview {
    pub name: String,
    pub kind: String,
    pub command: String,
    pub args: Vec<String>,
    pub url: String,
    pub env_keys: Vec<String>,
    pub header_keys: Vec<String>,
    pub source: String,
    /// Băm định nghĩa gốc, để thấy thay đổi giá trị env/header mà không trả giá trị ra ngoài.
    pub digest: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Manifest {
    pub name: String,
    pub description: String,
    pub skills: Vec<PluginSkill>,
    pub mcp: Vec<McpPreview>,
    pub ignored: Vec<String>,
    pub partial: bool,
    pub symlinks_skipped: usize,
}
