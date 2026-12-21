import { useCallback, useEffect, useRef, useState } from "react";
import { loadMap, loadSet, saveJson } from "./alertStorage";

const PIN_KEY = "cascade_pinned";
const UNREAD_KEY = "cascade_unread";
const READ_KEY = "cascade_read_at";

export type NotifPerm = NotificationPermission | "unsupported";

export function useThreadAlerts(
  activeThreadId: string | null,
  activeRunThreadId: string | null,
  threads: { id: string; title: string; updated_at: number; has_active_run?: boolean }[],
) {
  const [pinned, setPinned] = useState<Set<string>>(() => loadSet(PIN_KEY));
  const [unreadIds, setUnreadIds] = useState<Set<string>>(() => loadSet(UNREAD_KEY));
  const prevRunRef = useRef<string | null>(null);
  const prevBgRef = useRef<Set<string>>(new Set());
  const doneAtRef = useRef<Record<string, number>>({});
  const runRef = useRef(activeRunThreadId);
  runRef.current = activeRunThreadId;
  const activeRef = useRef(activeThreadId);
  const threadsRef = useRef(threads);
  const readAtRef = useRef<Record<string, number>>(loadMap(READ_KEY));
  activeRef.current = activeThreadId;
  threadsRef.current = threads;

  const markUnread = useCallback((id: string) => {
    setUnreadIds((prev) => {
      if (prev.has(id)) return prev;
      const next = new Set(prev);
      next.add(id);
      saveJson(UNREAD_KEY, [...next]);
      return next;
    });
  }, []);

  const markRead = useCallback((id: string) => {
    const cur = threadsRef.current.find((t) => t.id === id);
    readAtRef.current[id] = cur?.updated_at ?? Date.now();
    saveJson(READ_KEY, readAtRef.current);
    setUnreadIds((prev) => {
      if (!prev.has(id)) return prev;
      const next = new Set(prev);
      next.delete(id);
      saveJson(UNREAD_KEY, [...next]);
      return next;
    });
  }, []);

  useEffect(() => {
    let mapChanged = false;
    for (const t of threads) {
      const seen = readAtRef.current[t.id];
      if (!seen) {
        readAtRef.current[t.id] = t.updated_at;
        mapChanged = true;
      } else if (t.updated_at > seen) {
        if (t.id === activeRef.current && !document.hidden) {
          readAtRef.current[t.id] = t.updated_at;
          mapChanged = true;
        } else {
          markUnread(t.id);
        }
      }
    }
    if (mapChanged) saveJson(READ_KEY, readAtRef.current);
  }, [threads, markUnread]);

  // Unread + desktop notification when a run finishes; deduped across SSE and polling sources.
  const notifyDone = useCallback(
    (id: string) => {
      if (id === activeRef.current && !document.hidden) return;
      if (Date.now() - (doneAtRef.current[id] ?? 0) < 15_000) return;
      doneAtRef.current[id] = Date.now();
      markUnread(id);
      if (typeof Notification === "undefined" || Notification.permission !== "granted") return;
      const title = threadsRef.current.find((t) => t.id === id)?.title ?? "Cascade";
      try {
        new Notification("Cascade", { body: `${title} đã trả lời xong`, tag: `cascade-${id}` });
      } catch {
        /* ignore */
      }
    },
    [markUnread],
  );

  useEffect(() => {
    const prevRun = prevRunRef.current;
    prevRunRef.current = activeRunThreadId;
    const stillBg = prevRun ? threadsRef.current.some((t) => t.id === prevRun && t.has_active_run) : false;
    if (prevRun && prevRun !== activeRunThreadId && !stillBg) notifyDone(prevRun);
  }, [activeRunThreadId, notifyDone]);

  useEffect(() => {
    const running = new Set(threads.filter((t) => t.has_active_run).map((t) => t.id));
    for (const id of running) delete doneAtRef.current[id];
    for (const id of prevBgRef.current) {
      if (running.has(id) || id === runRef.current || !threads.some((t) => t.id === id)) continue;
      notifyDone(id);
    }
    prevBgRef.current = running;
  }, [threads, notifyDone]);

  useEffect(() => {
    if (activeThreadId) markRead(activeThreadId);
  }, [activeThreadId, markRead]);

  useEffect(() => {
    const clearVisible = () => {
      if (!document.hidden && activeRef.current) markRead(activeRef.current);
    };
    document.addEventListener("visibilitychange", clearVisible);
    window.addEventListener("focus", clearVisible);
    return () => {
      document.removeEventListener("visibilitychange", clearVisible);
      window.removeEventListener("focus", clearVisible);
    };
  }, [markRead]);

  // Chỉ đếm chat còn tồn tại: danh sách lưu trong trình duyệt còn giữ mã của chat đã xoá.
  const live = threads.length ? new Set([...unreadIds].filter((id) => threads.some((t) => t.id === id))) : new Set<string>();
  useEffect(() => {
    document.title = live.size > 0 ? `(${live.size}) Cascade` : "Cascade";
    return () => { document.title = "Cascade"; };
  }, [live.size]);

  const togglePin = useCallback((id: string) => {
    setPinned((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      saveJson(PIN_KEY, [...next]);
      return next;
    });
  }, []);

  return { pinned, togglePin, unreadIds: live, markRead };
}
