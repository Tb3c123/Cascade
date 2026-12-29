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
    case "channel_updated":
      return { ...snap, channels: upsert(snap.channels, ev.channel) };
    case "message_created":
      return snap.messages.some((m) => m.id === ev.message.id) ? snap : { ...snap, messages: [...snap.messages, ev.message] };
    case "issue_upserted":
      return { ...snap, issues: upsert(snap.issues ?? [], ev.issue) };
    case "run_updated":
      return { ...snap, runs: upsert(snap.runs ?? [], ev.run) };
    case "room_updated":
      // Bản phát qua WS không kèm mã mời: giữ lại trường đang có.
      return { ...snap, room: { ...snap.room, ...ev.room } };
    case "project_upserted":
      return { ...snap, projects: upsert(snap.projects ?? [], ev.project) };
    case "project_deleted":
      return { ...snap, projects: (snap.projects ?? []).filter((p) => p.id !== ev.project_id) };
    case "message_updated": {
      const { issue_id } = ev.message;
      if (!issue_id) return { ...snap, messages: upsert(snap.messages, ev.message) };
      const list = snap.comments?.[issue_id];
      return list ? { ...snap, comments: { ...snap.comments, [issue_id]: upsert(list, ev.message) } } : snap;
    }
    case "comment_created": {
      const list = snap.comments?.[ev.issue_id] ?? [];
      if (list.some((c) => c.id === ev.comment.id)) return snap;
      const next = [...list, ev.comment].sort((a, b) => a.created_at - b.created_at);
      return { ...snap, comments: { ...snap.comments, [ev.issue_id]: next } };
    }
    case "member_updated":
      return { ...snap, members: upsert(snap.members, ev.member) };
    case "ai_halted":
      return { ...snap, room: { ...snap.room, ai_halted_at: ev.ai_halted_at, ai_halted_by: ev.ai_halted_by } };
    case "member_revoked":
      return { ...snap, members: snap.members.filter((m) => m.id !== ev.member_id), online_member_ids: snap.online_member_ids.filter((m) => m !== ev.member_id) };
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
