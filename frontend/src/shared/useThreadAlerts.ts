import { useCallback, useEffect, useRef, useState } from "react";

const PIN_KEY = "omnichat_pinned";

function loadPinned(): Set<string> {
  try {
    const raw = localStorage.getItem(PIN_KEY);
    const parsed = raw ? (JSON.parse(raw) as unknown) : [];
    return Array.isArray(parsed) ? new Set(parsed.filter((x): x is string => typeof x === "string")) : new Set();
  } catch {
    return new Set();
  }
}

export type NotifPerm = NotificationPermission | "unsupported";

function readPerm(): NotifPerm {
  return typeof Notification !== "undefined" ? Notification.permission : "unsupported";
}

export function useThreadAlerts(
  activeThreadId: string | null,
  activeRunThreadId: string | null,
  threads: { id: string; title: string }[],
) {
  const [pinned, setPinned] = useState<Set<string>>(loadPinned);
  const [unreadIds, setUnreadIds] = useState<Set<string>>(() => new Set());
  const [notifPerm, setNotifPerm] = useState<NotifPerm>(readPerm);
  const prevRunRef = useRef<string | null>(null);
  const activeRef = useRef(activeThreadId);
  const threadsRef = useRef(threads);
  activeRef.current = activeThreadId;
  threadsRef.current = threads;

  const markRead = useCallback((id: string) => {
    setUnreadIds((prev) => {
      if (!prev.has(id)) return prev;
      const next = new Set(prev);
      next.delete(id);
      return next;
    });
  }, []);

  useEffect(() => {
    const prevRun = prevRunRef.current;
    prevRunRef.current = activeRunThreadId;
    if (!prevRun || prevRun === activeRunThreadId) return;
    if (prevRun === activeRef.current && !document.hidden) return;
    setUnreadIds((prev) => {
      if (prev.has(prevRun)) return prev;
      const next = new Set(prev);
      next.add(prevRun);
      return next;
    });
    if (typeof Notification !== "undefined" && Notification.permission === "granted") {
      const title = threadsRef.current.find((t) => t.id === prevRun)?.title ?? "OmniChat";
      try {
        new Notification("OmniChat", { body: `${title} đã trả lời xong`, tag: `omnichat-${prevRun}` });
      } catch {
        /* ignore */
      }
    }
  }, [activeRunThreadId]);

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
      try {
        localStorage.setItem(PIN_KEY, JSON.stringify([...next]));
      } catch {
        /* ignore */
      }
      return next;
    });
  }, []);

  const requestNotif = useCallback(async () => {
    if (typeof Notification === "undefined") return setNotifPerm("unsupported");
    try {
      setNotifPerm(await Notification.requestPermission());
    } catch {
      /* ignore */
    }
  }, []);

  return { pinned, togglePin, unreadIds, markRead, notifPerm, requestNotif };
}
