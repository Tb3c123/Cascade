import type { ProjectMcpItem } from "./projectApi";

export type ProjectMode = "inherit" | "enable" | "disable";
export const PROJECT_MODES: ProjectMode[] = ["inherit", "enable", "disable"];

export const modeOf = (override: boolean | null): ProjectMode =>
  override === null ? "inherit" : override ? "enable" : "disable";

/** Nhãn nút; "Kế thừa" kèm trạng thái toàn cục đang được kế thừa. */
export function modeLabel(mode: ProjectMode, globalEnabled: boolean): string {
  if (mode === "enable") return "Bật riêng";
  if (mode === "disable") return "Tắt riêng";
  return `Kế thừa (${globalEnabled ? "bật" : "tắt"})`;
}

/** Số mục đang ghi đè; mục hệ thống bị khóa không tính. */
export const countOverrides = (items: ProjectMcpItem[]) => items.filter((i) => !i.locked && i.override !== null).length;

/** Trạng thái hiệu lực theo từng CLI nhận MCP theo lượt chạy. */
export function effective(item: ProjectMcpItem): { cli: "Claude" | "Codex"; on: boolean }[] {
  return [{ cli: "Claude", on: item.effective_claude }, { cli: "Codex", on: item.effective_codex }];
}

/** "Bật riêng" không vượt cổng duyệt: báo khi đã bật mà vẫn không CLI nào nạp. */
export const enabledButIdle = (item: ProjectMcpItem) =>
  !item.locked && item.override === true && !item.effective_claude && !item.effective_codex;
