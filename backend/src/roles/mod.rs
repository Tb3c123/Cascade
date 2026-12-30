//! Vai subagent (`roles.json`): 12 vai mẫu, ghi đè toàn cục/dự án, quyền và lời dặn tiêm vào prompt.

pub mod defaults;
pub mod mention;
pub mod resolve;
pub mod routes;
pub mod store;
mod validate;
pub mod verify_guard;
pub mod worker;

pub use mention::parse_leading_mention;
pub use resolve::{list, resolve_one};
pub use store::forget_workspace;

use serde::{Deserialize, Serialize};

/// Trần lời dặn của một vai.
pub const MAX_PROMPT_BYTES: usize = 4096;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RoleDef {
    pub name: String,
    pub aliases: Vec<String>,
    /// `plan` | `dev` | `qc` | `deliver`
    pub stage: String,
    pub when: String,
    pub description: String,
    pub prompt: String,
    /// `auto` | `agy` | `claude` | `codex`
    pub cli: String,
    /// `light` | `balanced` | `deep` | `orchestrator`
    pub tier: String,
    /// `read_only` | `verify` | `write`
    pub permission: String,
    pub skills: Vec<String>,
    pub enabled: bool,
}

/// Vai mới chưa khai gì thì chỉ đọc.
impl Default for RoleDef {
    fn default() -> Self {
        Self {
            name: String::new(), aliases: Vec::new(), stage: "dev".into(), when: String::new(),
            description: String::new(), prompt: String::new(), cli: "auto".into(), tier: "balanced".into(),
            permission: "read_only".into(), skills: Vec::new(), enabled: true,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct RoleItem {
    pub id: String,
    #[serde(flatten)]
    pub def: RoleDef,
    pub builtin: bool,
    /// `builtin` | `global` | `project`
    pub source: &'static str,
    /// Đang che một định nghĩa khác (vai mẫu, hoặc bản toàn cục).
    pub overridden: bool,
}

impl RoleItem {
    /// CLI người dùng đã tự cấu hình cho vai; CLI kế thừa từ `role_routes` không tính.
    pub fn pinned_cli(&self) -> Option<&str> {
        (self.source != "builtin" && self.def.cli != "auto").then_some(self.def.cli.as_str())
    }
}
