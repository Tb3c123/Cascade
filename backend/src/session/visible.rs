//! Phần người dùng nhìn thấy của một tin: bỏ suy nghĩ nội bộ và dữ liệu thẻ worker.

const HIDDEN: [(&str, &str); 2] =
    [("[CASCADE_THINKING]", "[/CASCADE_THINKING]"), ("[CASCADE_WORKERS]", "[/CASCADE_WORKERS]")];

/// Thẻ mở mà không có thẻ đóng thì giữ nguyên, thà thừa chữ còn hơn mất câu trả lời.
pub fn visible(content: &str) -> String {
    let mut text = content.to_string();
    for (open, close) in HIDDEN {
        while let Some(start) = text.find(open) {
            let Some(len) = text[start..].find(close) else { break };
            text.replace_range(start..start + len + close.len(), "");
        }
    }
    text.trim().to_string()
}
