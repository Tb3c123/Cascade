// Hàm thuần cho Teams Room: gộp sự kiện WS, kiểm tra link, định dạng hiển thị.
import type { RoomSnapshot, RoomWsEvent } from "../api/rooms";

function upsert<T extends { id: string }>(list: T[], item: T): T[] {
  return list.some((x) => x.id === item.id) ? list.map((x) => (x.id === item.id ? item : x)) : [...list, item];
}

/** Áp một sự kiện vào snapshot; áp lại cùng sự kiện không tạo bản trùng. */
export function applyRoomEvent(snap: RoomSnapshot, ev: RoomWsEvent): RoomSnapshot {
  switch (ev.type) {
    case "presence":
      return { ...snap, online_member_ids: ev.online_member_ids };
    case "channel_created":
      return { ...snap, channels: upsert(snap.channels, ev.channel) };
    case "message_created":
      return snap.messages.some((m) => m.id === ev.message.id) ? snap : { ...snap, messages: [...snap.messages, ev.message] };
    case "task_upserted":
      return { ...snap, tasks: upsert(snap.tasks, ev.task) };
    default:
      return snap;
  }
}

/** Link do máy khác gửi: chỉ mở http(s); đường dẫn tương đối tính theo máy Host. */
export function safeLink(url: string, base: string): string | null {
  if (!url) return null;
  try {
    const full = new URL(url, `${base}/`);
    return /^https?:$/.test(full.protocol) ? full.href : null;
  } catch {
    return null;
  }
}

export const initial = (name: string) => (Array.from(name.trim())[0] ?? "?").toUpperCase();

const clock = new Intl.DateTimeFormat("vi-VN", { timeZone: "Asia/Ho_Chi_Minh", hour: "2-digit", minute: "2-digit", day: "2-digit", month: "2-digit" });
/** Giây epoch → giờ Việt Nam. */
export const vnClock = (seconds: number) => clock.format(seconds * 1000);
