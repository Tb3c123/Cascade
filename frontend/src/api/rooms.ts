// Teams Room: kiểu dữ liệu, API phía máy này (/api/rooms*) và phía Peer (cùng origin hoặc máy Host).
import { ApiError, apiFetch, jsonBody } from "./client";

// biome-ignore format: compact
export interface TeamRoom { id: string; name: string; workspace_id: string | null; host_name: string; invite_code?: string; invite_expires_at: number; created_at: number }
// biome-ignore format: compact
export interface JoinedRoom { id: string; host_url: string; room_id: string; room_name: string; member_id: string; peer_token: string; display_name: string; device_label: string; local_workspace_id?: string | null; joined_at?: number }
export interface RoomChannelItem { id: string; room_id: string; name: string; created_at: number }
// biome-ignore format: compact
export interface RoomMember { id: string; room_id: string; display_name: string; device_label: string; role: "host" | "member"; joined_at: number; last_seen_at: number }
// biome-ignore format: compact
export interface RoomMessage { id: string; room_id: string; channel_id: string; member_id: string; sender_name: string; device_label: string; body: string; report_url: string; branch: string; created_at: number }
export type TaskStatus = "todo" | "doing" | "done";
// biome-ignore format: compact
export interface RoomTask { id: string; room_id: string; title: string; assignee: string; status: TaskStatus; branch: string; report_url: string; created_at: number; updated_at: number }
// biome-ignore format: compact
export interface RoomSnapshot { room: TeamRoom; channels: RoomChannelItem[]; members: RoomMember[]; online_member_ids: string[]; messages: RoomMessage[]; tasks: RoomTask[] }
export type RoomWsEvent =
  | { type: "presence"; online_member_ids: string[] }
  | { type: "channel_created"; channel: RoomChannelItem }
  | { type: "message_created"; message: RoomMessage }
  | { type: "task_upserted"; task: RoomTask };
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

async function peer<T>(t: RoomTarget, path: string, method = "GET", body?: unknown): Promise<T> {
  const url = `/api/rooms/${encodeURIComponent(t.roomId)}${path}`;
  const init: RequestInit = { method, body: body === undefined ? undefined : jsonBody(body) };
  if (!t.hostUrl) return apiFetch<T>(url, init);
  const headers = new Headers(body === undefined ? {} : { "Content-Type": "application/json" });
  if (t.token) headers.set("Authorization", `Bearer ${t.token}`);
  // Máy khác: không gửi cookie, và lỗi 401 ở đó không được đăng xuất phiên cục bộ.
  const res = await fetch(t.hostUrl + url, { ...init, headers, credentials: "omit" }).catch(() => {
    throw new ApiError(0, "network", "network_error");
  });
  const data = await res.json().catch(() => null);
  if (!res.ok) throw new ApiError(res.status, `http_${res.status}`, data?.error?.message ?? data?.message ?? "");
  return data as T;
}

export function errorText(e: unknown): string {
  if (!(e instanceof ApiError)) return "Có lỗi xảy ra, hãy thử lại.";
  if (e.code === "network") return "Không kết nối được tới máy chủ phòng. Kiểm tra địa chỉ (trang https chỉ gọi được Host https).";
  return e.message || `Máy chủ phòng báo lỗi ${e.status}.`;
}

export const listRooms = () => apiFetch<{ hosted: TeamRoom[]; joined: JoinedRoom[] }>("/api/rooms");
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
export const createChannel = (t: RoomTarget, name: string) => peer<RoomChannelItem>(t, "/channels", "POST", { name });
export const sendMessage = (t: RoomTarget, req: { channel_id: string; body: string; report_url?: string; branch?: string }) =>
  peer<RoomMessage>(t, "/messages", "POST", req);
export const createTask = (t: RoomTarget, req: { title: string; assignee?: string; branch?: string; report_url?: string }) =>
  peer<RoomTask>(t, "/tasks", "POST", req);
export const updateTask = (t: RoomTarget, id: string, req: Partial<Pick<RoomTask, "title" | "assignee" | "status" | "branch" | "report_url">>) =>
  peer<RoomTask>(t, `/tasks/${encodeURIComponent(id)}`, "PATCH", req);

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
