// Thông báo gom chung của máy này (chuông): danh sách và đánh dấu đã đọc.
import { apiFetch, jsonBody } from "./client";

export interface NotificationItem {
  id: number;
  kind: "message" | "ping" | "reply" | "run_done" | "run_failed";
  title: string;
  body: string;
  /** Trường không áp dụng là chuỗi rỗng; `host_url` rỗng = phòng của máy này. */
  thread_id: string;
  host_url: string;
  room_id: string;
  channel_id: string;
  issue_id: string;
  message_id: string;
  created_at: number;
  read_at: number | null;
}

type ReadBody =
  | { ids: number[] }
  | { up_to_id: number }
  | { thread_id: string }
  | { host_url: string; room_id: string; channel_id: string };

export const fetchNotifications = (afterId?: number, limit = 50) =>
  apiFetch<{ items: NotificationItem[]; unread: number; latest_id: number }>(`/api/notifications?limit=${limit}${afterId ? `&after_id=${afterId}` : ""}`);

export const markNotificationsRead = (body: ReadBody) =>
  apiFetch<{ unread: number }>("/api/notifications/read", { method: "POST", body: jsonBody(body) });
