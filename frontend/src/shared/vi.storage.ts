export const storageVi = {
  open: "Quản lý hội thoại CLI", title: "Hội thoại CLI", loading: "Đang quét dung lượng…", failed: "Không tải được dữ liệu. Thử lại.",
  all: "Tất cả", orphan: "Mồ côi", old: "Quá 30 ngày", bySize: "Dung lượng", byAge: "Cũ nhất",
  free: "Ngoài dự án", empty: "Không có hội thoại nào khớp bộ lọc.", noTokens: "token: không có dữ liệu",
  tokens: (n: string) => `${n} token`, count: (n: number) => `${n} hội thoại`, orphans: (n: number) => `${n} mồ côi`,
  external: "Ngoài Cascade", orphanBadge: "Mồ côi", linked: (t: string) => `Luồng: ${t}`,
  view: "Xem", hide: "Ẩn", you: "Bạn", noContent: "Không có nội dung văn bản để hiển thị.",
  running: "Đang chạy", recent: "Vừa dùng", pinned: "Ghim (Lead)", unknown: "Không rõ trạng thái", unlock: "Mở khoá",
  selected: (n: number, size: string) => `Đã chọn ${n} · ${size}`, review: "Xem trước khi xoá",
  confirmTitle: (n: number, size: string) => `Xoá vĩnh viễn ${n} hội thoại (${size})?`,
  confirmNote: "Không hoàn tác được. Tin nhắn trong Cascade được giữ lại.", confirm: "Xoá vĩnh viễn",
  done: (n: number, size: string) => `Đã xoá ${n} hội thoại, giải phóng ${size}.`, skipped: "Không xoá được:",
  cleanupFailed: (items: string[]) => `Đã xoá trong Cascade, nhưng ${items.length} phiên CLI chưa xoá được (mở Hội thoại CLI để dọn): ${items.join("; ")}`,
};
