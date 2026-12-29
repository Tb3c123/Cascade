import type { ThreadRow } from "../api/types";

export type WorktreeState = "preparing" | "ready" | "failed";
export interface WorktreeStatus {
  state: WorktreeState; step: "branch" | "share" | "ready" | ""; error: string;
  attempt: number; has_pending: boolean; branch: string; base_ref: string;
}

/** Máy chủ cũ không trả `worktree_state`: coi như đã sẵn sàng. */
export const worktreeStateOf = (v?: WorktreeState | null): WorktreeState => v ?? "ready";

/** Bước hiện tại (0 = tạo nhánh, 1 = nối tệp, 2 = sẵn sàng); chưa rõ bước thì tính là bước đầu. */
export const worktreeProgressStep = (state: WorktreeState, step: WorktreeStatus["step"] = "") =>
  state === "ready" || step === "ready" ? 2 : step === "share" ? 1 : 0;

/** Trạng thái hiển thị của bước `index` khi đang ở bước `current`. */
export const worktreeStepStatus = (index: number, current: number, state: WorktreeState): "done" | "active" | "todo" | "error" => {
  if (state === "ready" || index < current) return "done";
  if (index > current) return "todo";
  return state === "failed" ? "error" : "active";
};

export interface MergeConflict { error: string; files: string[]; base_ref: string; pushed: boolean }

/** Đọc thân lỗi 409 `merge_conflict`; thân khác dạng (hoặc thiếu `base_ref`) thì trả `null`. */
export function parseMergeConflict(body: unknown): MergeConflict | null {
  const b = body as Partial<MergeConflict> & { code?: unknown } | null | undefined;
  if (b?.code !== "merge_conflict" || typeof b.base_ref !== "string" || !b.base_ref) return null;
  const files = Array.isArray(b.files) ? b.files.filter((f): f is string => typeof f === "string") : [];
  return { error: typeof b.error === "string" ? b.error : "", files, base_ref: b.base_ref, pushed: b.pushed === true };
}

/** Chat Teams (kể cả lượt chạy cho máy khác) không được nhờ agent rebase. */
export const isTeamThread = (t?: Pick<ThreadRow, "kind" | "is_remote_run">) =>
  !t || t.kind === "team_issue" || t.kind === "team_ping" || !!t.is_remote_run;

/** Tin gửi vào chính chat đang xung đột. Nhánh đã push thì merge để không phải force push. */
export function buildRebasePrompt({ branch, baseRef, files, pushed }: { branch: string; baseRef: string; files: string[]; pushed: boolean }): string {
  const command = pushed ? `git merge ${baseRef}` : `git rebase ${baseRef}`;
  const list = files.length ? files.map((f) => `- ${f}`).join("\n") : "- (chưa rõ tệp nào, hãy kiểm tra bằng git status)";
  return [
    `Gộp nhánh ${branch} vào ${baseRef} đang bị xung đột.`,
    pushed ? "Nhánh này đã được push nên không rebase và không force push." : "",
    `Hãy chạy \`${command}\` trong worktree hiện tại và xử lý xung đột ở các tệp:`,
    list,
    "Sau đó hoàn tất (commit hoặc continue), chạy test kiểm tra rồi báo lại để tôi bấm Gộp. Đừng tự gộp vào nhánh gốc.",
  ].filter(Boolean).join("\n");
}
