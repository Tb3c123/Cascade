export const updatesVi = {
  version: "Phiên bản", latest: (v: string) => `Mới nhất ${v}`, upToDate: "Đang là bản mới nhất",
  unknown: "Không kiểm tra được bản mới", mixed: "Các container đang khác phiên bản",
  update: "Cập nhật", confirm: "Xác nhận: đổi cho mọi container", rollback: "Lùi bản", check: "Kiểm tra lại",
  checking: "Đang kiểm tra bản mới…", checked: "Đã kiểm tra xong.",
  working: "Đang chạy, có thể mất vài phút…", done: (v: string) => `Xong, đang dùng ${v}.`, failed: "Không thực hiện được.",
  toast: (list: string) => `Có bản CLI mới: ${list}. Bấm vào chip CLI trên thanh trên cùng để mở Quản lý CLI và cập nhật.`, dismiss: "Đã hiểu",
};
