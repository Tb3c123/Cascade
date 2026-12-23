export const kb = {
  title: "Bảng việc", project: "Dự án Kanboard", newCard: "Thẻ mới", refresh: "Tải lại",
  loading: "Đang tải Kanboard…", retry: "Thử lại", failed: "Không thể kết nối Kanboard.",
  noProject: "Chưa có dự án nào gắn với Kanboard.",
  notConfigured: "Chưa cấu hình kết nối Kanboard.", openSettings: "Mở Cài đặt",
  cardTitle: "Tiêu đề thẻ", cardDesc: "Mô tả", column: "Cột", create: "Tạo thẻ", needTitle: "Nhập tiêu đề thẻ.",
  columnOf: (id: number) => `Cột của thẻ #${id}`,
  noThread: "Chưa có hội thoại", running: "đang chạy", emptyColumn: "Chưa có thẻ",
  detail: (id: number) => `Chi tiết thẻ #${id}`, close: "Đóng", noDesc: "Chưa có mô tả.",
  missing: "Thẻ này không còn mở trên bảng.",
  threads: "Hội thoại liên kết", openInChat: "Mở trong Chat",
  run: "Chạy nhanh", runBtn: "▶ Chạy thẻ này", starting: "Đang tạo hội thoại…", mode: "Chế độ",
  turboWarn: "Turbo bỏ qua hỏi duyệt và sandbox.",
  search: "Tìm tên hoặc #id…", filters: { all: "Tất cả", noRelease: "Ẩn Phát hành", crew: "Có Bàn tròn" },
  noMatch: "Không có thẻ khớp", more: (n: number) => `Xem thêm (${n} thẻ)`,
  runCrew: "▶ Chạy bằng Bàn tròn", crewProposed: "Chờ duyệt Bàn tròn", crewDone: "Bàn tròn: xong", crewCancelled: "Bàn tròn: đã hạ",
  crewWorking: (n: number) => `● Bàn tròn: ${n} đang chạy`, crewActive: (n: number) => `Bàn tròn: ${n} thành viên`,
  crewPrompt: "Arthur: đọc get_cli_budget, rồi dùng crew_propose lập Kế hoạch phân bổ Lean Crew (chỉ khi có ≥2 mảng độc lập; QA/Docs dùng gói light). Chờ PO duyệt, chưa tự thực thi. Nếu việc không đủ 2 mảng thì nói rõ và đề xuất làm đơn.",
  comments: "Bình luận", noComment: "Chưa có bình luận.", newComment: "Bình luận mới", send: "Gửi",
  runFailed: "Không tạo được hội thoại cho thẻ này.",
  notSent: "Đã tạo hội thoại cho thẻ nhưng chưa gửi vì bạn đã chuyển sang hội thoại khác.",
};

export const errorText = (error: unknown) => (error instanceof Error && error.message ? error.message : kb.failed);
