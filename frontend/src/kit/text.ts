import type { KitUpdateState } from "./api";

export const kitStateLabel: Record<KitUpdateState, string> = {
  ok: "Mới nhất", checking: "Đang kiểm tra", waiting_idle: "Chờ rảnh để cập nhật",
  local_edits: "Có tệp sửa tay", diverged: "Cần xử lý lệch", offline: "Ngoại tuyến",
  local_only: "Chỉ cục bộ", error: "Lỗi cập nhật",
};

export function formatKitTime(seconds: number | null): string {
  if (seconds === null || !Number.isFinite(seconds) || seconds <= 0) return "Chưa có";
  return new Intl.DateTimeFormat("vi-VN", {
    timeZone: "Asia/Ho_Chi_Minh", hour: "2-digit", minute: "2-digit", day: "2-digit", month: "2-digit",
  }).format(new Date(seconds * 1000));
}

export const kitVi = {
  title: "Nguồn kiến thức",
  intro: "Luật, skill, mẫu và tool dùng chung cho mọi dự án và cả ba CLI.",
  failed: "Không đọc được nguồn kiến thức.",
  auto: "Tự động cập nhật (mỗi 6 giờ)", checkNow: "Kiểm tra ngay",
  checked: "Kiểm tra gần nhất", updatedAt: "Cập nhật gần nhất", warning: "Cần chú ý",
  loading: "Đang tải…", updateFailed: "Không thể kiểm tra cập nhật.",
  projects: "Luật trong các dự án",
  projectsIntro: "Mỗi dự án giữ một bản luật sinh từ kit (.agents, .claude, .codex, .mcp.json) để cả ba CLI đọc được. AGENTS.md riêng của dự án không bị đụng tới.",
  projectsLoading: "Đang so luật các dự án với kit…",
  noBridge: "Kit này chưa có tool đồng bộ dự án (tools/project_loader/cli_bridge.py).",
  inSync: "Khớp với kit", drift: (n: number) => `${n} tệp cũ`,
  allInSync: (n: number) => `Cả ${n} dự án đã khớp với kit.`,
  someDrift: (n: number) => `${n} dự án đang dùng luật cũ.`,
  sync: "Đồng bộ dự án",
  synced: (n: number) => n ? `Đã ghi lại luật cho ${n} dự án.` : "Các dự án đã khớp, không phải ghi gì.",
  syncFailed: (e: string) => `Đã cập nhật kit nhưng chưa đồng bộ được dự án: ${e}`,
  library: "Thư viện kit",
  libraryIntro: "Vai trò, skill và luật mà cả ba CLI đọc. Bấm một mục để đọc ngay bên cạnh.",
  views: "Phần hiển thị", viewLibrary: "Thư viện & Đọc tại chỗ", viewSync: "Đồng bộ dự án",
  reader: "Khung đọc", readerHint: "Chọn một Agent, Skill hoặc Luật bên trái để đọc nội dung tại chỗ.",
  back: "← Quay lại", agents: "Agent", skills: "Skill", rules: "Luật",
  agentsNote: (n: number) => `${n} vai trò mô tả trong luật nhóm. Bấm để mở tệp đó.`,
  search: "Tìm skill theo tên hoặc nội dung", noMatch: "Không có skill nào khớp.",
  source: { system: "Hệ thống", custom: "Tùy chỉnh", plugin: "Plugin" },
  remoteFailed: "Không đọc được nội dung Skill.",
  missing: "CATALOG có tên nhưng kit thiếu SKILL.md", empty: "Kit chưa có mục nào ở đây.",
};
