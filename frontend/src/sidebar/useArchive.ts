import { useCallback, useEffect, useState } from "react";
import { listArchivedThreads, setThreadArchived } from "../api/archive";
import type { ThreadRow } from "../api/types";

interface Deps {
  threads: ThreadRow[];
  upsert: (row: ThreadRow) => void;
  removeMain: (id: string) => void;
  write: <T>(job: () => Promise<T>) => Promise<T>;
  onError: () => void;
}

/** Danh sách "Đã cất". `refreshKey` đổi (vd. vừa xóa dự án) thì tải lại. */
export function useArchive(authenticated: boolean, refreshKey: number, { threads, upsert, removeMain, write, onError }: Deps) {
  const [items, setItems] = useState<ThreadRow[]>([]);
  const [cursor, setCursor] = useState<number | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: refreshKey explicitly requests a reload.
  useEffect(() => {
    if (!authenticated) return;
    let alive = true;
    void listArchivedThreads()
      .then((page) => { if (alive) { setItems(page.items); setCursor(page.next_cursor); } })
      .catch(() => { if (alive) onError(); });
    return () => { alive = false; };
  }, [authenticated, refreshKey, onError]);
  const loadMore = useCallback(() => {
    void listArchivedThreads(cursor)
      .then((page) => {
        setItems((old) => [...old, ...page.items.filter((t) => !old.some((o) => o.id === t.id))]);
        setCursor(page.next_cursor);
      })
      .catch(onError);
  }, [cursor, onError]);
  const drop = useCallback((id: string) => setItems((old) => old.filter((t) => t.id !== id)), []);
  /** Trả `archived_at` mới để chat đang mở cập nhật theo. */
  const setArchived = async (id: string, archived: boolean) => {
    const row = (archived ? threads : items).find((t) => t.id === id);
    const { archived_at } = await write(() => setThreadArchived(id, archived));
    drop(id);
    if (archived) {
      removeMain(id);
      if (row) setItems((old) => [{ ...row, archived_at }, ...old]);
    } else if (row) upsert({ ...row, archived_at: null });
    return archived_at;
  };
  // Gửi tin vào chat đã cất thì máy chủ tự mở lại: đã có ở danh sách chính thì không hiện ở đây nữa.
  const visible = items.filter((i) => !threads.some((t) => t.id === i.id));
  return { items: visible, hasMore: cursor !== null, loadMore, setArchived, drop };
}
