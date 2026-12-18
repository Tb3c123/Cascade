//! Danh sách MCP gợi ý. Tên gói và giấy phép kiểm bằng `npm view` ngày 18/12/2026.
//! `{data_dir}`, `{shared_dir}` trong args/env được thay khi chạy.

pub enum Secret {
    /// Biến môi trường của server stdio.
    Env(&'static str),
    /// Header của server http, giá trị = `prefix` + khóa.
    Header { name: &'static str, prefix: &'static str },
}

pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub purpose: &'static str,
    /// Trống nghĩa là server http (dùng `url`).
    pub command: &'static str,
    pub args: &'static [&'static str],
    pub url: &'static str,
    pub env: &'static [(&'static str, &'static str)],
    pub secret: Option<Secret>,
    pub secret_required: bool,
    pub secret_label: &'static str,
    pub needs: &'static str,
    pub license: &'static str,
    /// Tệp phải có thì mới dùng được (vd tool trong kit).
    pub requires_file: Option<&'static str>,
}

impl Preset {
    pub fn is_http(&self) -> bool { self.command.is_empty() }
}

/// Chromium cài trong image (PO 18/12); container chạy root nên cần `--no-sandbox`.
const CHROMIUM: &str = "/usr/bin/chromium";

pub static PRESETS: &[Preset] = &[
    Preset {
        id: "context7", name: "Context7", purpose: "Tra tài liệu thư viện đúng phiên bản",
        command: "npx", args: &["-y", "@upstash/context7-mcp"], url: "", env: &[],
        secret: Some(Secret::Env("CONTEXT7_API_KEY")), secret_required: false, secret_label: "Khóa Context7 (tuỳ chọn, tăng hạn mức)",
        needs: "Không bắt buộc gì", license: "MIT", requires_file: None,
    },
    Preset {
        id: "github", name: "GitHub", purpose: "Issue, PR, review, Actions",
        command: "", args: &[], url: "https://api.githubcopilot.com/mcp/", env: &[],
        secret: Some(Secret::Header { name: "Authorization", prefix: "Bearer " }), secret_required: true,
        secret_label: "Token cá nhân (PAT) của GitHub",
        needs: "Token cá nhân, chỉ cấp quyền cần dùng", license: "MIT", requires_file: None,
    },
    Preset {
        id: "playwright", name: "Playwright", purpose: "Mở web, chụp màn hình, kiểm giao diện",
        command: "npx", args: &["-y", "@playwright/mcp@latest", "--headless", "--isolated", "--no-sandbox", "--executable-path", CHROMIUM],
        url: "", env: &[], secret: None, secret_required: false, secret_label: "",
        needs: "Chromium có sẵn trong image (/usr/bin/chromium)", license: "Apache-2.0", requires_file: Some(CHROMIUM),
    },
    Preset {
        id: "chrome-devtools", name: "Chrome DevTools", purpose: "Gỡ lỗi trang: console, mạng, hiệu năng",
        command: "npx", args: &["-y", "chrome-devtools-mcp@latest", "--headless", "--isolated", "--executablePath", CHROMIUM, "--chromeArg=--no-sandbox"],
        url: "", env: &[], secret: None, secret_required: false, secret_label: "",
        needs: "Chromium có sẵn trong image (/usr/bin/chromium)", license: "BSD-3-Clause", requires_file: Some(CHROMIUM),
    },
    Preset {
        id: "memory", name: "Memory", purpose: "Ghi nhớ dạng đồ thị giữa các phiên (trùng phần với memory_manager)",
        command: "npx", args: &["-y", "@modelcontextprotocol/server-memory"], url: "",
        env: &[("MEMORY_FILE_PATH", "{data_dir}/mcp-memory.jsonl")],
        secret: None, secret_required: false, secret_label: "",
        needs: "Không", license: "MIT", requires_file: None,
    },
    Preset {
        id: "sqlite-ro", name: "SQLite chỉ đọc", purpose: "Đọc cơ sở dữ liệu SQLite của dự án, không ghi được",
        command: "python3", args: &["{shared_dir}/tools/mcp_servers/sqlite_ro_mcp.py"], url: "", env: &[],
        secret: None, secret_required: false, secret_label: "",
        needs: "Tool trong kit (tools/mcp_servers)", license: "Trong kit", requires_file: Some("{shared_dir}/tools/mcp_servers/sqlite_ro_mcp.py"),
    },
];

pub fn find(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}
