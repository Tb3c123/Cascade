//! Đọc kết quả lệnh trạng thái đăng nhập của từng CLI và lời nhắc của `codex login --device-auth`.
//! Chỉ giữ cờ đã đăng nhập, cách đăng nhập và loại gói: không giữ email, tổ chức hay token.

use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct AuthState {
    pub cli: String,
    /// `None`: không rõ (thiếu binary, quá giờ, output lạ). Khi đó Cascade không chặn gì.
    pub logged_in: Option<bool>,
    /// `subscription` hoặc `api_key`.
    pub method: Option<String>,
    /// Loại gói nếu CLI cho biết, vd `pro`, `max`.
    pub plan: Option<String>,
    pub error: Option<String>,
}

fn state(cli: &str, logged_in: Option<bool>) -> AuthState {
    AuthState { cli: cli.into(), logged_in, ..Default::default() }
}

/// Bỏ mã màu ANSI (`ESC [ ... chữ`) để đọc output như chữ thường.
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        if chars.next() == Some('[') {
            for n in chars.by_ref() {
                if n.is_ascii_alphabetic() { break; }
            }
        }
    }
    out
}

/// Dòng lỗi gọn để hiện cho người dùng: dòng cuối không rỗng, tối đa 200 ký tự.
pub fn last_line(s: &str) -> Option<String> {
    let clean = strip_ansi(s);
    clean.lines().map(str::trim).rfind(|l| !l.is_empty()).map(|l| l.chars().take(200).collect())
}

/// `claude auth status --json`: `loggedIn`, `authMethod` (`claude.ai`, `none`, ...), `subscriptionType`.
pub fn claude(stdout: &str) -> AuthState {
    let Ok(v) = serde_json::from_str::<Value>(stdout.trim()) else {
        return AuthState { error: last_line(stdout), ..state("claude", None) };
    };
    let logged_in = v.get("loggedIn").and_then(Value::as_bool);
    let auth = v.get("authMethod").and_then(Value::as_str).unwrap_or("");
    let method = match auth {
        "" | "none" => None,
        a if a.contains("key") => Some("api_key".to_string()),
        _ => Some("subscription".to_string()),
    };
    let plan = v.get("subscriptionType").and_then(Value::as_str).filter(|p| !p.is_empty()).map(str::to_string);
    AuthState { method: method.filter(|_| logged_in == Some(true)), plan, ..state("claude", logged_in) }
}

/// `codex login status`: "Logged in using ChatGPT", "Logged in using an API key - …", "Not logged in".
pub fn codex(output: &str) -> AuthState {
    let text = strip_ansi(output).to_lowercase();
    if text.contains("not logged in") {
        return state("codex", Some(false));
    }
    if !text.contains("logged in") {
        return AuthState { error: last_line(output), ..state("codex", None) };
    }
    let method = if text.contains("api key") { "api_key" } else { "subscription" };
    AuthState { method: Some(method.into()), ..state("codex", Some(true)) }
}

/// `agy login --status`: thoát 0 nếu đã đăng nhập. agy thoát 1 với mọi lỗi (mạng, 429...), nên chỉ coi là
/// chưa đăng nhập khi nó báo "not signed in"; lỗi khác là không rõ.
pub fn agy(exit_code: Option<i32>, output: &str) -> AuthState {
    if exit_code == Some(0) {
        return AuthState { method: Some("subscription".into()), ..state("agy", Some(true)) };
    }
    if strip_ansi(output).to_lowercase().contains("not signed in") {
        return state("agy", Some(false));
    }
    AuthState { error: last_line(output), ..state("agy", None) }
}

/// Lấy URL và mã một lần từ lời nhắc của `codex login --device-auth`.
pub fn device_prompt(output: &str) -> (Option<String>, Option<String>) {
    let clean = strip_ansi(output);
    let words: Vec<&str> = clean.split_whitespace().collect();
    let url = words.iter().find(|w| w.starts_with("https://")).map(|w| w.trim_end_matches(['.', ',', ')']).to_string());
    let is_code = |w: &&&str| {
        let parts: Vec<&str> = w.split('-').collect();
        parts.len() == 2 && parts.iter().all(|p| p.len() >= 4 && p.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()))
    };
    let code = words.iter().find(is_code).map(|w| w.to_string());
    (url, code)
}
