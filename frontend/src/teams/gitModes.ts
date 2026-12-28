// Teams 0.32.1: một bộ nhãn tiếng Việt cho chế độ Git, dùng chung cho phòng và Project.
import type { PushMode } from "../api/rooms";

export const PUSH_MODES: [PushMode, string][] = [
  ["local", "Chỉ lưu trên máy"],
  ["branch", "Lưu + Đẩy nhánh riêng"],
  ["pr", "Lưu + Đẩy nhánh + Tạo PR"],
];

export const pushModeLabel = (mode: PushMode): string =>
  PUSH_MODES.find(([key]) => key === mode)?.[1] ?? mode;

/** Gộp các bước đã chọn thành chế độ backend hiểu; PR luôn kéo theo đẩy nhánh. */
export const modeFromSteps = (push: boolean, pr: boolean): PushMode =>
  pr ? "pr" : push ? "branch" : "local";

export const stepsFromMode = (mode: PushMode) => ({ push: mode !== "local", pr: mode === "pr" });
