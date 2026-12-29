import type { WorktreeStatus } from "../topbar/worktreeModel";
import { ApiError, apiFetch, getCsrfToken, jsonBody } from "./client";
import type {
  AttachmentRow,
  CliName,
  CliPref,
  EffortLevel,
  ExecutionMode,
  MessageRow,
  SendMessageReq,
  SendMessageResp,
  ThreadDetail,
  ThreadRow,
  TierName,
} from "./types";

export interface Page<T> {
  items: T[];
  next_cursor: number | null;
}
export interface CreateThreadReq {
  title: string;
  workspace_id: string | null;
  execution_mode?: ExecutionMode;
  agent_role?: string;
  skills?: string[];
  preferred_cli?: CliPref;
  preferred_tier?: TierName;
  preferred_model?: string;
  preferred_effort?: EffortLevel;
  /** Làm trên nhánh git riêng (worktree) của dự án. */
  worktree?: boolean;
  /** Thẻ Kanboard mà hội thoại này thực hiện. */
  kanboard_task_id?: number;
  kanboard_project_id?: number;
}
export type PatchThreadReq = Partial<Omit<CreateThreadReq, "workspace_id" | "worktree" | "kanboard_task_id" | "kanboard_project_id">>;

function qs(params: Record<string, string | number | boolean | null | undefined>): string {
  const u = new URLSearchParams();
  for (const [k, v] of Object.entries(params)) {
    if (v !== undefined && v !== null && v !== "") u.set(k, String(v));
  }
  const s = u.toString();
  return s ? `?${s}` : "";
}

const tp = (id: string) => `/api/threads/${encodeURIComponent(id)}`;
const post = (body?: unknown): RequestInit => ({
  method: "POST",
  ...(body === undefined ? {} : { body: jsonBody(body) }),
});

export function listThreads(q?: string, cursor?: number | null, limit = 50) {
  return apiFetch<Page<ThreadRow> & { pinned?: ThreadRow[] }>(`/api/threads${qs({ q, cursor, limit })}`);
}
export function setThreadPin(id: string, pinned: boolean): Promise<ThreadRow> {
  return apiFetch<ThreadRow>(`${tp(id)}/pin`, { method: "PUT", body: jsonBody({ pinned }) });
}
export function importThreadPins(ids: string[]) {
  return apiFetch<{ imported: number; skipped: number }>("/api/threads/pins/import", post({ ids }));
}
export function createThread(req: CreateThreadReq): Promise<ThreadRow> {
  return apiFetch<ThreadRow>("/api/threads", post(req));
}
export function getThread(id: string): Promise<ThreadDetail> {
  return apiFetch<ThreadDetail>(tp(id));
}
export function patchThread(id: string, req: PatchThreadReq): Promise<ThreadRow> {
  return apiFetch<ThreadRow>(tp(id), { method: "PATCH", body: jsonBody(req) });
}
/** Nhánh riêng còn việc chưa gộp thì máy chủ trả 409; `confirmDrop` hỏi người dùng rồi xóa hẳn. */
export async function deleteThread(id: string, cleanupNative = true, confirmDrop?: (msg: string) => boolean) {
  type Res = { deleted: boolean; cleanup?: { failed: string[] } };
  const del = (discard: boolean) =>
    apiFetch<Res>(`${tp(id)}${qs({ cleanup_native: cleanupNative, discard_branch: discard || undefined })}`, { method: "DELETE" });
  try {
    return await del(false);
  } catch (e) {
    const branch = e instanceof ApiError && e.status === 409 && e.message.includes("xóa luôn nhánh");
    if (branch && confirmDrop?.(e.message)) return del(true);
    throw e;
  }
}
export function mergeThread(id: string) {
  return apiFetch<{ result: "ff" | "merge" | "nothing"; branch: string; base_ref: string }>(`${tp(id)}/merge`, post());
}
/** Gắn tệp đính kèm (máy chủ trả theo số thứ tự tin) vào từng tin nhắn. */
export async function listMessages(id: string, cursor?: number | null, limit = 100): Promise<Page<MessageRow>> {
  type Res = Page<MessageRow> & { attachments?: Record<string, MessageRow["attachments"]> };
  const page = await apiFetch<Res>(`${tp(id)}/messages${qs({ cursor, limit })}`);
  return { ...page, items: page.items.map((m) => ({ ...m, attachments: page.attachments?.[String(m.seq)] })) };
}
/** Worktree còn đang chuẩn bị thì máy chủ trả 202 `queued` và tự gửi tin khi xong. */
export function sendMessage(id: string, req: SendMessageReq) {
  return apiFetch<SendMessageResp | { queued: true; worktree_state: "preparing" }>(`${tp(id)}/messages`, post(req));
}
export const getWorktreeStatus = (id: string) => apiFetch<WorktreeStatus>(`${tp(id)}/worktree`);
export const retryWorktree = (id: string) => apiFetch<WorktreeStatus>(`${tp(id)}/worktree/retry`, post());
export function stopRun(id: string, runId: string): Promise<void> {
  return apiFetch<void>(`${tp(id)}/stop`, post({ run_id: runId }));
}
export function rolloverThread(id: string, prepare = false, zeroCost = false) {
  type Res = { needs_handoff?: boolean; new_thread?: ThreadRow | null; handoff_prompt?: string | null };
  return apiFetch<Res>(`${tp(id)}/rollover`, post({ prepare, zero_cost: zeroCost }));
}
export function compactThread(id: string, cli: CliName) {
  type Res = { cli: CliName; compacted: boolean; ctx_tokens: number | null; message?: string };
  return apiFetch<Res>(`${tp(id)}/compact`, post({ cli }));
}
export function attachSession(id: string, cli: CliName, nativeId: string) {
  return apiFetch<{ attached: boolean; created_by_app: boolean }>(
    `${tp(id)}/attach-session`,
    post({ cli, native_id: nativeId }),
  );
}
export function revertThreadMessages(id: string, seq: number, restoreGit = false) {
  return apiFetch<{ deleted: number; git_restored: boolean }>(
    `${tp(id)}/revert`,
    post({ seq, restore_git: restoreGit }),
  );
}
export function uploadAttachment(threadId: string, file: File, onProgress?: (pct: number) => void): Promise<AttachmentRow> {
  const fd = new FormData();
  fd.append("thread_id", threadId);
  fd.append("file", file);
  if (!onProgress || typeof XMLHttpRequest === "undefined") {
    return apiFetch<AttachmentRow>("/api/attachments", { method: "POST", body: fd });
  }
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    xhr.open("POST", "/api/attachments");
    xhr.withCredentials = true;
    const csrf = getCsrfToken();
    if (csrf) xhr.setRequestHeader("x-csrf-token", csrf);
    xhr.upload.onprogress = (e) => {
      if (e.lengthComputable && e.total > 0) onProgress(Math.min(99, Math.round((e.loaded / e.total) * 100)));
    };
    xhr.onload = () => {
      if (xhr.status >= 200 && xhr.status < 300) {
        try { resolve(JSON.parse(xhr.responseText) as AttachmentRow); }
        catch { reject(new Error("Phản hồi tải tệp không hợp lệ.")); }
      } else {
        reject(new Error(`Tải tệp thất bại (${xhr.status})`));
      }
    };
    xhr.onerror = () => reject(new Error("Lỗi kết nối khi tải tệp."));
    xhr.send(fd);
  });
}
