import type { RolePermission, RoleStage } from "../../api/roles";

export const STAGES: RoleStage[] = ["plan", "dev", "qc", "deliver"];
export const PERMISSIONS: RolePermission[] = ["read_only", "verify", "write"];

export const stageLabel: Record<RoleStage, string> = {
  plan: "Lập kế hoạch & Thiết kế",
  dev: "Thực thi · Dev",
  qc: "Kiểm chứng · QC",
  deliver: "Bàn giao",
};
export const permissionLabel: Record<RolePermission, string> = {
  read_only: "Chỉ đọc",
  verify: "Verify",
  write: "Ghi mã",
};
export const permissionHint: Record<RolePermission, string> = {
  read_only: "Chỉ đọc mã và tài liệu, không sửa tệp.",
  verify: "Được chạy test, cấm sửa tệp.",
  write: "Được sửa mã trong phạm vi được giao.",
};

export const rolesText = {
  tab: "Đội hình & Vai trò",
  intro: "Cấu hình subagent, quyền thực thi và system prompt cho từng vai. Gọi vai bằng @ trong ô chat.",
  global: "Toàn cục",
  project: "Theo dự án",
  pickProject: "Chọn dự án",
  noProjects: "Chưa có dự án",
  add: "+ Thêm vai trò",
  resetAll: "Khôi phục mặc định",
  confirmResetGlobal: "Khôi phục mặc định toàn bộ vai ở phạm vi Toàn cục? Mọi tùy chỉnh toàn cục sẽ mất.",
  confirmResetProject: "Gỡ toàn bộ tùy chỉnh vai của dự án này?",
  confirmDiscard: "Vai đang sửa có thay đổi chưa lưu. Bỏ thay đổi?",
  confirmReset: (name: string) => `Gỡ tùy chỉnh của vai “${name}” ở phạm vi này?`,
  confirmDelete: (name: string) => `Xóa vai “${name}”?`,
  loading: "Đang tải…",
  loadFailed: "Không tải được danh sách vai.",
  saveFailed: "Không lưu được vai trò.",
  saved: "Đã lưu vai trò.",
  list: (n: number) => `Danh sách vai trò (${n})`,
  emptyStage: "Chưa có vai",
  pickRole: "Chọn một vai trong danh sách hoặc thêm vai mới.",
  newRole: "Vai trò mới",
  overridden: "Ghi đè",
  off: "Tắt",
  enabled: "Đang bật",
  disabled: "Đang tắt",
  id: "ID (slug)",
  name: "Tên hiển thị",
  aliases: "Bí danh @ (cách nhau bằng dấu phẩy)",
  stage: "Tầng",
  when: "Điều kiện kích hoạt",
  description: "Mô tả ngắn",
  permission: "Quyền",
  cli: "CLI",
  tier: "Tầng model",
  skills: "Skill mặc định (slug, cách nhau bằng dấu phẩy)",
  prompt: "System Prompt",
  promptTooLong: "Prompt vượt trần dung lượng, hãy rút gọn trước khi lưu.",
  save: "Lưu vai trò",
  resetOne: "Đặt lại vai này",
  remove: "Xóa vai trò",
  errId: "ID chỉ gồm chữ thường, số, dấu gạch ngang (tối đa 48 ký tự).",
  errIdTaken: "ID này đã tồn tại.",
  errName: "Cần nhập tên hiển thị.",
};

export const tierLabel = { light: "Nhẹ", balanced: "Cân bằng", deep: "Sâu", orchestrator: "Điều phối" } as const;
export const cliOptionLabel = { auto: "Auto", agy: "agy", claude: "claude", codex: "codex" } as const;
