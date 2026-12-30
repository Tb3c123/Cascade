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
  search: "Tìm tên hoặc #id…", filters: { all: "Tất cả", noRelease: "Ẩn Phát hành", factory: "Có dây chuyền" },
  noMatch: "Không có thẻ khớp", more: (n: number) => `Xem thêm (${n} thẻ)`,
  factoryStatus: { proposed: "Chờ duyệt", waiting_po: "Chờ PO quyết", done: "Xong", cancelled: "Đã hủy" },
  factoryRound: (round: number, max: number, running: boolean) => `Vòng ${round}/${max}${running ? " · đang chạy" : ""}`,
  factoryHint: "Nếu việc đủ lớn theo quy tắc điều phối, mở dây chuyền bằng factory_propose và chờ PO duyệt.",
  comments: "Bình luận", noComment: "Chưa có bình luận.", newComment: "Bình luận mới", send: "Gửi",
  runFailed: "Không tạo được hội thoại cho thẻ này.",
  notSent: "Đã tạo hội thoại cho thẻ nhưng chưa gửi vì bạn đã chuyển sang hội thoại khác.",
};

export const errorText = (error: unknown) => (error instanceof Error && error.message ? error.message : kb.failed);
