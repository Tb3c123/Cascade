// Tiền tố "[Wrap-up]" phải khớp REQUEST_PREFIX trong backend/src/orchestrator/handoff_prompt.rs.
export const HANDOFF_REQUEST = `[Wrap-up] Viết prompt bàn giao để tôi dán vào chat mới.
Đặt toàn bộ prompt giữa một dòng \`~~~handoff\` và một dòng \`~~~\`, tối đa 40 dòng, tiếng Việt, giờ VN.
Gồm: dự án và đường dẫn, hiện trạng, việc còn lại theo thứ tự, điều đang chờ tôi quyết, ràng buộc, tệp cần đọc trước.
Người đọc chưa biết gì về chat này. Không sửa tệp, không chạy lệnh làm thay đổi hệ thống.`;
