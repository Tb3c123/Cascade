import { useCallback, useEffect, useRef, useState } from "react";
import { type NotificationItem, fetchNotifications, markNotificationsRead } from "../api/notifications";
import { type Viewing, isViewing } from "./notificationModel";

const POLL_MS = 10_000;
type ReadBody = Parameters<typeof markNotificationsRead>[0];
const mark = (items: NotificationItem[], ids: Set<number>) => items.map((n) => (ids.has(n.id) && !n.read_at ? { ...n, read_at: Math.floor(Date.now() / 1000) } : n));

// Chỉ hỗ trợ trực tiếp trên trình duyệt máy tính qua HTTPS; Chrome Android đòi Service Worker nên bị bỏ qua.
function popup(n: NotificationItem) {
  if (typeof Notification === "undefined" || Notification.permission !== "granted") return;
  try {
    new Notification(n.title || "Cascade", { body: n.body, tag: `cascade-n${n.id}` });
  } catch {
    /* ignore */
  }
}

/** Poll thông báo (kể cả khi ẩn tab), bắn thông báo trình duyệt cho mục mới và đánh dấu đã đọc. */
export function useNotifications(enabled: boolean, threadId: string | null) {
  const [items, setItems] = useState<NotificationItem[]>([]);
  const [unread, setUnread] = useState(0);
  const [room, setRoom] = useState<Viewing["room"]>(null);
  const state = useRef({ items, unread });
  const viewRef = useRef<Viewing>({});
  viewRef.current = { threadId, room };
  // Mốc của lần tải đầu: mục cũ hơn không bắn thông báo trình duyệt.
  const baseline = useRef<number | null>(null);
  // Đã bấm đọc nhưng máy chủ chưa ghi xong: lượt poll về muộn không được làm mục "chưa đọc" lại.
  const pending = useRef(new Set<number>());

  const commit = useCallback((next: NotificationItem[], count: number) => {
    state.current = { items: next, unread: count };
    setItems(next);
    setUnread(count);
  }, []);
  const unreadWhere = useCallback((match: (n: NotificationItem) => boolean) =>
    state.current.items.filter((n) => !n.read_at && match(n)).map((n) => n.id), []);
  /** Đánh dấu ngay trên màn hình, rồi lấy lại tổng chưa đọc theo máy chủ. */
  const send = useCallback((ids: number[], body: ReadBody) => {
    for (const id of ids) pending.current.add(id);
    commit(mark(state.current.items, new Set(ids)), Math.max(0, state.current.unread - ids.length));
    const done = () => { for (const id of ids) pending.current.delete(id); };
    markNotificationsRead(body).then((res) => { done(); commit(state.current.items, res.unread); }, done);
  }, [commit]);
  const read = useCallback((ids: number[]) => {
    const fresh = unreadWhere((n) => ids.includes(n.id));
    if (fresh.length) send(fresh, { ids: fresh });
  }, [send, unreadWhere]);
  const sweep = useCallback(() => {
    if (!document.hidden) read(unreadWhere((n) => isViewing(n, viewRef.current)));
  }, [read, unreadWhere]);
  // Vừa mở chat hoặc kênh: đọc cả phạm vi đó, gồm mục cũ ngoài 50 mục đã tải và mục chưa kịp poll.
  const openScope = useCallback(() => {
    if (document.hidden || !state.current.unread) return;
    const { threadId: thread, room: at } = viewRef.current;
    const match = (n: NotificationItem) => isViewing(n, viewRef.current);
    if (at?.channelId) send(unreadWhere(match), { host_url: at.hostUrl, room_id: at.roomId, channel_id: at.channelId });
    else if (thread) send(unreadWhere(match), { thread_id: thread });
    else sweep();
  }, [send, sweep, unreadWhere]);

  useEffect(() => {
    if (!enabled) return;
    let alive = true;
    let busy = false;
    const poll = async () => {
      if (busy) return;
      busy = true;
      try {
        const res = await fetchNotifications();
        if (!alive) return;
        const since = baseline.current;
        const next = mark(res.items, pending.current);
        const stale = res.items.filter((n) => !n.read_at && pending.current.has(n.id)).length;
        baseline.current = Math.max(since ?? 0, res.latest_id);
        commit(next, Math.max(0, res.unread - stale));
        if (since !== null) {
          const fresh = next.filter((n) => n.id > since && !n.read_at && (document.hidden || !isViewing(n, viewRef.current)));
          for (const n of fresh.slice(0, 3)) popup(n);
        }
        sweep();
      } catch {
        // Máy chủ bản cũ hoặc mất mạng: lượt sau thử lại.
      } finally {
        busy = false;
      }
    };
    void poll();
    const timer = window.setInterval(poll, POLL_MS);
    return () => { alive = false; window.clearInterval(timer); baseline.current = null; commit([], 0); };
  }, [enabled, commit, sweep]);

  // Đổi chat, kênh, hoặc quay lại tab thì đọc luôn mục đang hiện trước mắt.
  // biome-ignore lint/correctness/useExhaustiveDependencies: chạy lại khi nơi đang xem đổi.
  useEffect(() => { openScope(); }, [threadId, room, openScope]);
  useEffect(() => {
    document.addEventListener("visibilitychange", sweep);
    window.addEventListener("focus", sweep);
    return () => { document.removeEventListener("visibilitychange", sweep); window.removeEventListener("focus", sweep); };
  }, [sweep]);

  const readThread = useCallback((id: string) => {
    const ids = unreadWhere((n) => n.thread_id === id);
    if (ids.length) send(ids, { thread_id: id });
  }, [send, unreadWhere]);
  /** "Đọc hết": tới mục mới nhất đang thấy, mục đến sau vẫn giữ chưa đọc. */
  const readAll = useCallback(() => {
    const upTo = Math.max(0, ...state.current.items.map((n) => n.id));
    if (upTo) send(unreadWhere(() => true), { up_to_id: upTo });
  }, [send, unreadWhere]);

  return { items, unread, read, readThread, readAll, view: setRoom };
}
