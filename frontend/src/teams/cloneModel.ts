// Logic thuần của clone Dự án và phiên Issue (không import runtime để test trực tiếp).
export interface CloneJob {
  job_id: string;
  /** `running`/`error` là tên máy chủ đang dùng cho `cloning`/`failed` trong hợp đồng. */
  status: "cloning" | "linking" | "running" | "done" | "failed" | "error" | "cancelled";
  workspace_id: string | null;
  error: string | null;
  agent_configs: string[];
  default_plan: boolean;
}

export interface IssueThread {
  thread_id: string;
  agent_id: string;
  is_remote_run: boolean;
  is_current: boolean;
  busy: boolean;
  done_at: number | null;
  updated_at: number;
}

export type CloneView = "nogit" | "ready" | "running" | "conflict" | "failed" | "linked";

export const isRunning = (job?: CloneJob | null): boolean =>
  job?.status === "cloning" || job?.status === "linking" || job?.status === "running";

export function cloneView(s: { url: string; workspaceId: string; job?: CloneJob | null; conflict?: boolean; error?: string }): CloneView {
  if (isRunning(s.job)) return "running";
  if (s.workspaceId || s.job?.status === "done") return "linked";
  if (s.conflict) return "conflict";
  if (s.error || s.job?.status === "failed" || s.job?.status === "error") return "failed";
  return s.url.trim() ? "ready" : "nogit";
}

/** `409 { code: "existing_repo", dir, error }`: thư mục cùng kho đã có sẵn. */
export function existingRepo(e: unknown): { dir: string; message: string } | null {
  const err = e as { status?: number; code?: string; body?: { dir?: unknown; error?: unknown } } | null;
  if (err?.status !== 409 || err.code !== "existing_repo") return null;
  const { dir, error } = err.body ?? {};
  return { dir: typeof dir === "string" ? dir : "", message: typeof error === "string" ? error : "" };
}

export const trustLabel = (isRemoteRun: boolean) =>
  isRemoteRun
    ? { text: "Hạn chế", tone: "limited", title: "Lượt do máy khác yêu cầu: quyền được tách riêng" }
    : { text: "Tin cậy", tone: "trusted", title: "Lượt do chính máy này yêu cầu" };

export const threadState = (t: Pick<IssueThread, "busy" | "is_current">): string =>
  [t.is_current ? "Đang dùng" : "Phiên cũ", t.busy ? "đang bận" : ""].filter(Boolean).join(" · ");

export const configWarning = (files?: string[]): string =>
  files?.length ? `Phát hiện tệp cấu hình agent (${files.join(", ")}) — chat đầu tiên mặc định chế độ Plan.` : "";
