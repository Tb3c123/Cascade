// Hàm thuần cho chuông: gộp tin thường theo kênh và xét mục nào đang được xem.
import type { NotificationItem } from "../api/notifications";

/** Nơi người dùng đang đứng: chat đang mở, kênh hoặc Issue trong phòng đang hiện. */
export interface Viewing {
  threadId?: string | null;
  room?: { hostUrl: string; roomId: string; channelId?: string; issueId?: string } | null;
}

export interface NotificationGroup {
  key: string;
  /** Mục mới nhất của nhóm: dùng để hiện và để mở. */
  latest: NotificationItem;
  ids: number[];
  unread: number;
  text: string;
}

export const sameHost = (a?: string | null, b?: string | null) => (a ?? "") === (b ?? "");

export function isViewing(n: NotificationItem, v: Viewing): boolean {
  if (n.thread_id) return n.thread_id === v.threadId;
  const room = v.room;
  if (!room || n.room_id !== room.roomId || !sameHost(n.host_url, room.hostUrl)) return false;
  if (n.issue_id) return n.issue_id === room.issueId;
  return !!n.channel_id && n.channel_id === room.channelId;
}

/** Tên kênh lấy từ tiêu đề (`… # ten-kenh`); không có thì dùng nguyên tiêu đề. */
const place = (title: string) => /#\s*[^\s#][^#]*$/.exec(title)?.[0].replace(/^#\s*/, "# ").trim() ?? title;

/** Mới nhất đứng trước. Chỉ tin thường được gộp; ping, rep và lượt chạy giữ riêng. */
export function groupNotifications(items: NotificationItem[]): NotificationGroup[] {
  const groups = new Map<string, NotificationGroup>();
  for (const n of [...items].sort((a, b) => b.id - a.id)) {
    const fresh = n.read_at ? 0 : 1;
    const key = n.kind === "message" ? `${n.host_url ?? ""}|${n.room_id}|${n.channel_id}|${n.issue_id ?? ""}|${fresh}` : `n${n.id}`;
    const group = groups.get(key);
    if (!group) {
      groups.set(key, { key, latest: n, ids: [n.id], unread: fresh, text: n.title });
      continue;
    }
    group.ids.push(n.id);
    group.unread += fresh;
    group.text = fresh ? `${group.ids.length} tin mới ở ${place(group.latest.title)}` : `${group.ids.length} tin ở ${place(group.latest.title)}`;
  }
  return [...groups.values()];
}
