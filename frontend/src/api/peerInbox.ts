// Hộp duyệt nhận việc Peer: chỉ gọi API cục bộ của máy này.
import { apiFetch, jsonBody } from "./client";
import type { CliName, ExecutionMode, TierName } from "./types";

export interface PeerInboxItem {
  run_id: string; joined_room_id: string; room_id: string; room_name: string; host_url: string;
  issue_id: string; issue_code: string; title: string; description: string; branch: string;
  requested_by: string; agent_id: string; content_hash: string; status: string; fetched_at: number;
}
export interface ApprovePeerRunReq {
  workspace_id: string; cli: CliName; tier?: TierName;
  execution_mode?: Extract<ExecutionMode, "plan" | "edit" | "auto">;
  /** Mã băm của đúng nội dung người dùng đã xem; lệch thì máy chủ trả 409. */
  content_hash: string;
}

const path = (runId: string, action: string) => `/api/rooms/peer/inbox/${encodeURIComponent(runId)}/${action}`;

export const listPeerInbox = async () => (await apiFetch<{ items: PeerInboxItem[] }>("/api/rooms/peer/inbox")).items;
export const approvePeerRun = (runId: string, req: ApprovePeerRunReq) =>
  apiFetch<{ ok: boolean; thread_id: string; run_id: string }>(path(runId, "approve"), { method: "POST", body: jsonBody(req) });
export const dismissPeerRun = (runId: string) => apiFetch<{ ok: boolean }>(path(runId, "dismiss"), { method: "POST", body: jsonBody({}) });
