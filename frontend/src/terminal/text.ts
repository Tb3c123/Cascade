const clock = (unix: number) =>
  new Date(unix * 1000).toLocaleTimeString("vi-VN", { hour: "2-digit", minute: "2-digit", timeZone: "Asia/Ho_Chi_Minh" });
const day = (unix: number) =>
  new Date(unix * 1000).toLocaleString("vi-VN", { dateStyle: "short", timeStyle: "short", timeZone: "Asia/Ho_Chi_Minh" });
const modeName = (m: string) => (m === "shell" ? "Shell đầy đủ" : m === "login" ? "Chỉ đăng nhập" : "Tắt");

export const errText = (e: unknown) => (e instanceof Error && e.message ? e.message : "Không thực hiện được, thử lại.");

export const termVi = {
  panel: "Terminal web",
  off: "Đang tắt",
  onLogin: "Bật · Chỉ đăng nhập",
  onShell: "Bật · có Shell đầy đủ",
  locked: "Máy chủ đã khóa terminal web (CASCADE_TERMINAL=off).",
  active: (mode: string, at: number) => `Đang mở ${modeName(mode)} từ ${clock(at)}`,
  closeSession: "Đóng phiên",
  enable: "Bật",
  disable: "Tắt",
  allowShell: "Cho phép Shell đầy đủ",
  denyShell: "Tắt Shell đầy đủ",
  openShell: "Mở Shell đầy đủ",
  rules: (idle: number, max: number) =>
    `Mỗi lần mở cần mã TOTP · một phiên cùng lúc · tự đóng sau ${idle / 60} phút không gõ, tối đa ${max / 60} phút, hoặc khi đăng xuất.`,
  shellWarn: "Shell đầy đủ chạy lệnh bất kỳ trong container với quyền của Cascade. Chỉ bật khi thật cần.",
  totpEnable: "Mã TOTP để bật",
  totpShell: "Mã TOTP để cho phép Shell đầy đủ",
  totpOpen: "Mã TOTP để mở terminal",
  confirm: "Xác nhận",
  cancel: "Thôi",
  audit: "Nhật ký gần đây",
  auditLine: (a: { at: number; event: string; mode: string; ip: string; reason: string }) => {
    const what = a.event === "open" ? "Mở" : a.event === "close" ? "Đóng" : "Đổi cài đặt";
    return `${day(a.at)} · ${what} · ${modeName(a.mode)} · ${a.ip}${a.reason ? ` · ${a.reason}` : ""}`;
  },
  openLogin: "Đăng nhập trong terminal web",
  loginNote: "Mở menu chỉ gồm lệnh đăng nhập chính chủ, không có shell.",
  enableNote: "Terminal web đang tắt; mã này bật nó (chế độ Chỉ đăng nhập) và mở luôn.",
  busy: "Đang có một phiên terminal mở.",
  title: (mode: string) => `Terminal · ${modeName(mode)}`,
  privacy: "Đừng chia sẻ màn hình này: đường dẫn và mã đăng nhập hiện ở đây.",
  connecting: "Đang kết nối…",
  ended: (reason: string) => `Phiên đã đóng: ${reason}.`,
  disconnected: "mất kết nối",
  close: "Đóng",
};
