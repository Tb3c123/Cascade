// Teams 0.41.0: clone Dự án cục bộ, gắn thư mục và các phiên của Issue. Chỉ gọi máy này.
import { apiFetch, jsonBody } from "../api/client";
import type { CloneJob, IssueThread } from "./cloneModel";

export interface CloneRequest {
  host_url: string;
  room_id: string;
  project_id?: string;
  url: string;
  branch?: string;
  name?: string;
  use_login?: boolean;
  link_existing?: boolean;
}

const enc = encodeURIComponent;
const job = (id: string) => `/api/rooms/local/clone/${enc(id)}`;

export const startRoomClone = (req: CloneRequest) =>
  apiFetch<{ job_id: string }>("/api/rooms/local/clone", { method: "POST", body: jsonBody(req) });
export const getRoomClone = (id: string) => apiFetch<CloneJob>(job(id));
export const cancelRoomClone = (id: string) => apiFetch<CloneJob | null>(job(id), { method: "DELETE" });
export const setRoomWorkspace = (hostUrl: string, roomId: string, workspaceId: string | null) =>
  apiFetch<void>("/api/rooms/local/workspace", { method: "PUT", body: jsonBody({ host_url: hostUrl, room_id: roomId, workspace_id: workspaceId }) });
export const listIssueThreads = (hostUrl: string, roomId: string, issueId: string) =>
  apiFetch<{ items: IssueThread[] }>(`/api/rooms/local/issue-threads?host_url=${enc(hostUrl)}&room_id=${enc(roomId)}&issue_id=${enc(issueId)}`);
