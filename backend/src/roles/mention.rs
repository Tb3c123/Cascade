//! Gọi thẳng `@vai` ở đầu tin nhắn, và chèn lời dặn của vai vào prompt đã dựng.

use super::{resolve, RoleItem};

/// Chỉ xét `@<token>` mở đầu; token có `/` hay `.` là đường dẫn tệp, không phải vai.
pub fn parse_leading_mention<'a>(content: &str, roles: &'a [RoleItem]) -> Option<&'a RoleItem> {
    let first = content.trim_start().strip_prefix('@')?.split(char::is_whitespace).next()?;
    let token = first.trim_end_matches([',', ':', ';', '!', '?', ')']);
    if token.is_empty() || token.contains(['/', '.']) { return None; }
    resolve::find(roles, token).filter(|r| r.def.enabled)
}

/// `[<nhãn>: <tên> (<id>) | Tầng: .. | Quyền: ..]` kèm lời dặn.
pub fn note(label: &str, role: &RoleItem) -> String {
    format!("[{label}: {} ({}) | Tầng: {} | Quyền: {}]\n{}\n\n",
        role.def.name, role.id, role.def.stage, role.def.permission, role.def.prompt)
}

/// Chèn ngay trước lời người gửi để khối `[Cascade Context]` vẫn đứng đầu prompt.
/// Lời giao việc `[Dispatch → …]` giữ dòng đầu để worker biết mình đang được giao.
pub fn inject(prompt: &mut String, user_text: &str, note: &str) {
    let mut at = prompt.rfind(user_text).unwrap_or(0);
    if user_text.starts_with("[Dispatch → ") {
        at += user_text.find('\n').map_or(0, |i| i + 1);
    }
    prompt.insert_str(at, note);
}
