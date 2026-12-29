// Teams Room: kiểu dữ liệu, API phía máy này (/api/rooms*) và phía Peer (cùng origin hoặc máy Host).
import { ApiError, apiFetch, jsonBody } from "./client";
import type { AttachmentMeta } from "./roomAttachments";
import type { TeamIssue, TeamIssueRun } from "./roomIssues";
import type { LocalProject, RoomGroup, RoomProject } from "./roomProjects";

// biome-ignore format: compact
export interface TeamRoom { id: string; name: string; workspace_id: string | null; host_name: string; invite_code?: string; invite_expires_at: number; created_at: number; git_repo_url?: string; git_base_branch?: string; git_push_mode?: PushMode; ai_halted_at?: number | null; ai_halted_by?: string | null }
export type PushMode = "branch" | "pr" | "local";
export type TargetKind = "human" | "ai";
export type PingStatus = "" | "sent" | "acked" | "working" | "replied";
// biome-ignore format: compact
export interface JoinedRoom { id: string; host_url: string; room_id: string; room_name: string; member_id: string; peer_token: string; display_name: string; device_label: string; local_workspace_id?: string | null; joined_at?: number }
export type Presence = "online" | "away" | "busy";
export type AiMode = "manual" | "away_plan" | "paused";
export type PingHold = "" | "plan_ready" | "limit" | "stopped";
export interface RoomChannelItem { id: string; room_id: string; name: string; created_at: number; description?: string; archived_at?: number | null }
// biome-ignore format: compact
export interface RoomMember { id: string; room_id: string; display_name: string; device_label: string; role: "host" | "member"; joined_at: number; last_seen_at: number; presence?: Presence; ai_mode?: AiMode; status?: Presence | "offline"; runtime_seen_at?: number | null }
// biome-ignore format: compact
export interface RoomMessage { id: string; room_id: string; channel_id: string; member_id: string; sender_name: string; device_label: string; body: string; report_url: string; branch: string; created_at: number; issue_id?: string; seq?: number; target_member_id?: string; reply_to_id?: string; ping_status?: PingStatus; commit_sha?: string; attachments?: AttachmentMeta[]; target_kind?: "" | TargetKind; kind?: "" | "chat" | "ai" | "comment"; reply_to_member_id?: string; hold?: PingHold | null; plan_thread_id?: string | null; plan_hash?: string | null }
// biome-ignore format: compact
export interface RoomSnapshot { room: TeamRoom; channels: RoomChannelItem[]; members: RoomMember[]; online_member_ids: string[]; messages: RoomMessage[]; protocol_version?: number; issues?: TeamIssue[]; runs?: TeamIssueRun[]; comments?: Record<string, RoomMessage[]>; projects?: RoomProject[]; features?: string[] }
export type RoomWsEvent =
  | { type: "presence"; online_member_ids: string[] }
  | { type: "channel_created"; channel: RoomChannelItem }
  | { type: "channel_updated"; channel: RoomChannelItem }
  | { type: "message_created"; message: RoomMessage }
  | { type: "issue_upserted"; issue: TeamIssue }
  | { type: "comment_created"; issue_id: string; comment: RoomMessage }
  | { type: "run_updated"; run: TeamIssueRun }
  | { type: "room_updated"; room: TeamRoom }
  | { type: "project_upserted"; project: RoomProject }
  | { type: "project_deleted"; project_id: string }
  | { type: "message_updated"; message: RoomMessage }
  | { type: "member_revoked"; member_id: string }
  | { type: "member_updated"; member: RoomMember }
  | { type: "ai_halted"; ai_halted_at: number | null; ai_halted_by: string | null };
/** Phòng đang mở. `hostUrl` rỗng = phòng do máy này làm Host. */
export interface RoomTarget { roomId: string; hostUrl: string; token: string }

export function parseRoomUrl(input: string): { hostUrl: string; roomId: string } | null {
  let raw = input.trim().replace(/\s+(?=rm_)/, "/room/").replace(/\/+(?=\/room\/)/, "");
  if (!raw) return null;
  if (!/^[a-z][a-z0-9+.-]*:\/\//i.test(raw)) raw = `${/^(localhost|127\.0\.0\.1)(:|\/)/.test(raw) ? "http" : "https"}://${raw}`;
  try {
    const url = new URL(raw);
    const match = /^(.*)\/room\/(rm_[A-Za-z0-9_-]+)\/*$/.exec(url.pathname);
    if (!match || !/^https?:$/.test(url.protocol) || url.username || url.password) return null;
    return { hostUrl: `${url.origin}${match[1].replace(/\/+$/, "")}`, roomId: match[2] };
  } catch {
    return null;
  }
}

export async function peerFetch(t: RoomTarget, path: string, method: string, body?: unknown): Promise<Response> {
  const url = `/api/rooms/${encodeURIComponent(t.roomId)}${path}`;
  // Ảnh (Blob) gửi byte thô theo đúng loại của nó; còn lại là JSON.
  const raw = body instanceof Blob;
  const headers = new Headers(body === undefined ? {} : { "Content-Type": raw ? body.type : "application/json" });
  if (t.token) headers.set("Authorization", `Bearer ${t.token}`);
  // Máy khác: không gửi cookie, và lỗi 401 ở đó không được đăng xuất phiên cục bộ.
  const init: RequestInit = { method, headers, body: body === undefined ? undefined : raw ? body : jsonBody(body), credentials: t.hostUrl ? "omit" : "same-origin" };
  const res = await fetch(t.hostUrl + url, init).catch(() => {
    throw new ApiError(0, "network", "network_error");
  });
  if (!res.ok) {
    const data = await res.json().catch(() => null);
    throw new ApiError(res.status, `http_${res.status}`, data?.error?.message ?? data?.message ?? "");
  }
  return res;
}

export async function peer<T>(t: RoomTarget, path: string, method = "GET", body?: unknown): Promise<T> {
  // Phòng của máy này dùng client chung để có CSRF và xử lý 401.
  if (!t.hostUrl) return apiFetch<T>(`/api/rooms/${encodeURIComponent(t.roomId)}${path}`, { method, body: body === undefined ? undefined : jsonBody(body) });
  return (await (await peerFetch(t, path, method, body)).json().catch(() => null)) as T;
}
export const peerText = async (t: RoomTarget, path: string) => (await peerFetch(t, path, "GET")).text();

export function errorText(e: unknown): string {
  if (!(e instanceof ApiError)) return "Có lỗi xảy ra, hãy thử lại.";
  if (e.code === "network") return "Không kết nối được tới máy chủ phòng. Kiểm tra địa chỉ (trang https chỉ gọi được Host https).";
  return e.message || `Máy chủ phòng báo lỗi ${e.status}.`;
}

export const listRooms = () => apiFetch<{ hosted: TeamRoom[]; joined: JoinedRoom[]; groups?: RoomGroup[]; local_projects?: LocalProject[] }>("/api/rooms");
// biome-ignore format: compact
export const createRoom = (req: { name: string; workspace_id?: string; host_name?: string; device_label?: string; invite_ttl_hours?: number }) =>
  apiFetch<RoomSnapshot>("/api/rooms", { method: "POST", body: jsonBody(req) });
export const deleteRoom = (id: string) => apiFetch<void>(`/api/rooms/${encodeURIComponent(id)}`, { method: "DELETE" });
export const inviteRoom = (id: string, ttl_hours = 72) =>
  apiFetch<{ invite_code: string; invite_expires_at: number }>(`/api/rooms/${encodeURIComponent(id)}/invite`, { method: "POST", body: jsonBody({ ttl_hours }) });
export const saveJoined = (req: Omit<JoinedRoom, "id" | "joined_at">) => apiFetch<JoinedRoom>("/api/rooms/joined", { method: "POST", body: jsonBody(req) });
export const deleteJoined = (id: string) => apiFetch<void>(`/api/rooms/joined/${encodeURIComponent(id)}`, { method: "DELETE" });

export const joinRoom = (t: RoomTarget, req: { invite_code: string; display_name: string; device_label: string }) =>
  peer<{ member_id: string; peer_token: string; snapshot: RoomSnapshot }>(t, "/join", "POST", req);
export const getSnapshot = (t: RoomTarget) => peer<RoomSnapshot>(t, "/snapshot");
export const sendMessage = (t: RoomTarget, req: { channel_id: string; body: string; report_url?: string; branch?: string; target_member_id?: string; reply_to_id?: string; attachment_ids?: string[]; target_kind?: TargetKind }) =>
  peer<RoomMessage>(t, "/messages", "POST", req);

export const createChannel = (t: RoomTarget, req: { name: string; description?: string }) => peer<RoomChannelItem>(t, "/channels", "POST", req);
export const updateChannel = (t: RoomTarget, cid: string, req: { name?: string; description?: string; archived?: boolean }) =>
  peer<RoomChannelItem>(t, `/channels/${encodeURIComponent(cid)}`, "PATCH", req);

export function openRoomSocket(t: RoomTarget, onEvent: (event: RoomWsEvent) => void): WebSocket {
  const base = (t.hostUrl || location.origin).replace(/^http/, "ws");
  const query = t.token ? `?token=${encodeURIComponent(t.token)}` : "";
  const ws = new WebSocket(`${base}/ws/rooms/${encodeURIComponent(t.roomId)}${query}`);
  ws.onmessage = (e) => {
    try {
      onEvent(JSON.parse(String(e.data)) as RoomWsEvent);
    } catch {
      // Bỏ qua khung không phải JSON.
    }
  };
  return ws;
}
