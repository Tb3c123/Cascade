//! Dấu của Wrap-up (bỏ từ 0.44.1), giữ lại để nhận ra tin cũ trong DB.

/// Dòng đầu của prompt bàn giao: tin có nó đã tự mang theo tóm tắt, không chèn lại lần nữa.
pub const MARKER: &str = "[Bàn giao Cascade]";
/// Tiền tố của yêu cầu do nút Wrap-up gửi: không phải câu hỏi của người dùng.
pub const REQUEST_PREFIX: &str = "[Wrap-up]";
