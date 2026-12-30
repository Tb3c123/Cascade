import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { importThreadPins, listThreads, setThreadPin } from "../api/threads";
import type { ThreadRow } from "../api/types";
import { watchBadges } from "../factory/badge";
import { getStored, loadSet } from "../shared/hooks/alertStorage";
import { mergeThreads, upsertRow } from "./threadList";
import { useArchive } from "./useArchive";

const LEGACY_PINS = "cascade_pinned";
const IMPORTED = "cascade.pins_imported_v1";

export function useThreadList(authenticated: boolean, onError: () => void, refreshKey = 0) {
  const [threads, setThreads] = useState<ThreadRow[]>([]);
  const writing = useRef(0);
  const epoch = useRef(0);

  /** Bỏ kết quả tải nếu trong lúc chờ có thay đổi ghim: dữ liệu đó đã cũ. */
  const load = useCallback(async (alive: () => boolean = () => true) => {
    const at = epoch.current;
    const page = await listThreads();
    if (alive() && writing.current === 0 && at === epoch.current) setThreads(mergeThreads(page.items, page.pinned));
  }, []);
  const write = useCallback(async <T,>(job: () => Promise<T>) => {
    writing.current++;
    epoch.current++;
    try { return await job(); }
    finally { writing.current--; epoch.current++; }
  }, []);

  // Nhập một lần ghim cũ còn nằm trong trình duyệt; lỗi thì lần mở sau thử lại.
  useEffect(() => {
    if (!authenticated) return;
    let ids: string[] = [];
    try { if (!getStored(IMPORTED)) ids = [...loadSet(LEGACY_PINS)].slice(-500); } catch { /* Storage is optional. */ }
    if (!ids.length) return;
    void write(() => importThreadPins(ids))
      .then(() => localStorage.setItem(IMPORTED, "1"))
      .catch(() => {})
      .finally(() => void load().catch(() => {}));
  }, [authenticated, load, write]);

  // Dây chuyền đổi trạng thái (SSE/poll của Dock) thì nhãn ở Sidebar đổi theo ngay.
  useEffect(() => watchBadges(setThreads), []);

  const pinned = useMemo(() => new Set(threads.filter((t) => t.pinned_at).map((t) => t.id)), [threads]);
  const togglePin = useCallback((id: string) => {
    const before = threads.find((t) => t.id === id)?.pinned_at ?? null;
    const set = (at: number | null) => setThreads((old) => old.map((t) => (t.id === id ? { ...t, pinned_at: at } : t)));
    set(before ? null : Math.floor(Date.now() / 1000));
    void write(() => setThreadPin(id, !before))
      .then((row) => set(row.pinned_at ?? null))
      .catch(() => { set(before); onError(); });
  }, [threads, write, onError]);

  const upsertThread = useCallback((thread: ThreadRow) => setThreads((old) => upsertRow(old, thread)), []);
  const removeMain = useCallback((id: string) => setThreads((old) => old.filter((t) => t.id !== id)), []);
  const archive = useArchive(authenticated, refreshKey, { threads, upsert: upsertThread, removeMain, write, onError });
  const removeLocalThread = useCallback((id: string) => { removeMain(id); archive.drop(id); }, [removeMain, archive.drop]);
  return { threads, pinned, togglePin, load, upsertThread, removeLocalThread, archive };
}
