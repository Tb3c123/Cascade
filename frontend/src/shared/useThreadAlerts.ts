import { useCallback, useEffect, useRef, useState } from "react";

const PIN_KEY = "omnichat_pinned";
const UNREAD_KEY = "omnichat_unread";
const READ_KEY = "omnichat_read_at";

function loadSet(key: string): Set<string> {
  try {
    const raw = localStorage.getItem(key);
    const parsed = raw ? (JSON.parse(raw) as unknown) : [];
    return Array.isArray(parsed) ? new Set(parsed.filter((x): x is string => typeof x === "string")) : new Set();
  } catch {
    return new Set();
  }
}

function loadMap(key: string): Record<string, number> {
  try {
    const raw = localStorage.getItem(key);
    const parsed = raw ? (JSON.parse(raw) as unknown) : null;
    return parsed && typeof parsed === "object" && !Array.isArray(parsed) ? (parsed as Record<string, number>) : {};
  } catch {
    return {};
  }
}

function saveJson(key: string, val: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(val));
  } catch {
    /* ignore */
  }
}

export type NotifPerm = NotificationPermission | "unsupported";

export function useThreadAlerts(
  activeThreadId: string | null,
  activeRunThreadId: string | null,
  threads: { id: string; title: string; updated_at: number }[],
) {
  const [pinned, setPinned] = useState<Set<string>>(() => loadSet(PIN_KEY));
  const [unreadIds, setUnreadIds] = useState<Set<string>>(() => loadSet(UNREAD_KEY));
  const prevRunRef = useRef<string | null>(null);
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

  useEffect(() => {
    const prevRun = prevRunRef.current;
    prevRunRef.current = activeRunThreadId;
    if (!prevRun || prevRun === activeRunThreadId) return;
    if (prevRun === activeRef.current && !document.hidden) return;
    markUnread(prevRun);
    if (typeof Notification !== "undefined" && Notification.permission === "granted") {
      const title = threadsRef.current.find((t) => t.id === prevRun)?.title ?? "OmniChat";
      try {
        new Notification("OmniChat", { body: `${title} đã trả lời xong`, tag: `omnichat-${prevRun}` });
      } catch {
        /* ignore */
      }
    }
  }, [activeRunThreadId, markUnread]);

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

  useEffect(() => {
    document.title = unreadIds.size > 0 ? `(${unreadIds.size}) OmniChat` : "OmniChat";
    return () => {
      document.title = "OmniChat";
    };
  }, [unreadIds.size]);

  const togglePin = useCallback((id: string) => {
    setPinned((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      saveJson(PIN_KEY, [...next]);
      return next;
    });
  }, []);

  return { pinned, togglePin, unreadIds, markRead };
}
