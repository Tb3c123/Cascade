import type { CliName, CliPref, ExecutionMode } from "../api/types";
import { vi } from "./vi";

export interface ModeInfo {
  id: ExecutionMode;
  className: string;
  label: string;
  description: string;
  icon: "lock" | "edit" | "bolt" | "alert";
}

// Nhãn Plan/Edit/Auto/Turbo là tên riêng (DESIGN.md §1) nên giữ nguyên tiếng Anh.
export const MODES: readonly ModeInfo[] = [
  { id: "plan", className: "mode-plan", label: "Plan", description: vi.modes.plan, icon: "lock" },
  { id: "edit", className: "mode-edit", label: "Edit", description: vi.modes.edit, icon: "edit" },
  { id: "auto", className: "mode-auto", label: "Auto", description: vi.modes.auto, icon: "bolt" },
  { id: "turbo", className: "mode-turbo", label: "Turbo", description: vi.modes.turbo, icon: "alert" },
];

// Cờ CLI thực tế mà backend/src/runner/* truyền theo từng chế độ.
const FLAGS: Record<CliName, Record<ExecutionMode, string>> = {
  agy: {
    plan: "agy --mode plan",
    edit: "agy --mode accept-edits",
    auto: "agy --mode auto",
    turbo: "agy --dangerously-skip-permissions",
  },
  claude: {
    plan: "claude --permission-mode plan",
    edit: "claude --permission-mode acceptEdits",
    auto: "claude --permission-mode auto",
    turbo: "claude --dangerously-skip-permissions",
  },
  codex: {
    plan: "codex --sandbox read-only",
    edit: "codex --sandbox workspace-write",
    auto: "codex --sandbox danger-full-access",
    turbo: "codex --dangerously-bypass-approvals-and-sandbox",
  },
};

const CLI_MODES: Record<CliPref, readonly ModeInfo[]> = {
  auto: MODES,
  agy: [
    { ...MODES[0], label: "Plan" },
    { ...MODES[1], label: "Accept edits" },
    { ...MODES[2], label: "Auto" },
    { ...MODES[3], label: "Skip perms" },
  ],
  claude: [
    { ...MODES[0], label: "Plan" },
    { ...MODES[1], label: "Accept edits" },
    { ...MODES[2], label: "Auto" },
    { ...MODES[3], label: "Bypass" },
  ],
  codex: [
    { ...MODES[0], label: "Read-only" },
    { ...MODES[1], label: "Workspace" },
    { ...MODES[2], label: "Full access" },
  ],
};

export function modesForCli(cli: CliPref): readonly ModeInfo[] {
  return CLI_MODES[cli] ?? MODES;
}

export function effectiveModeForCli(mode: ExecutionMode, cli: CliPref): ExecutionMode {
  return cli === "codex" && mode === "turbo" ? "auto" : mode;
}

export function getMode(mode: ExecutionMode): ModeInfo {
  return MODES.find((m) => m.id === mode) ?? MODES[2];
}

export function modeFlag(mode: ExecutionMode, cli: CliName): string {
  return FLAGS[cli][mode];
}

/** Câu mô tả đúng hành vi của CLI đang chọn. */
export function modeHint(mode: ExecutionMode, cli: CliPref): string {
  return cli === "auto" ? getMode(mode).description : vi.modes.notes[cli][mode];
}

export function formatModeTooltip(mode: ExecutionMode, cli: CliPref): string {
  const flag = cli === "auto" ? `Auto · ${modeFlag(mode, "agy")}` : modeFlag(mode, cli);
  return `${modeHint(mode, cli)} · ${flag}`;
}
