import { useCallback, useEffect, useState, useSyncExternalStore } from "react";
import { ApiError } from "../api/client";
import { getFactoryDispatches } from "./api";
import type { FactoryDispatchCard } from "./dispatchTypes";
import { readFactory, subscribe } from "./store";

const POLL_MS = 5000;
const open = (c: FactoryDispatchCard) => c.status !== "done" && c.status !== "cancelled";

/** Các phiên Factory đã điều từ một phòng; chỉ đọc DB, không gọi model. */
export function useDispatchCards(threadId: string | null, busy: boolean) {
  const [data, setData] = useState<{ id: string; cards: FactoryDispatchCard[]; failed: boolean } | null>(null);
  // Đề xuất ở phòng này đổi (vừa điều lệnh đi) thì tải lại.
  const session = useSyncExternalStore(subscribe, () => readFactory(threadId)?.session_id ?? null);
  const reload = useCallback(async () => {
    if (!threadId) return;
    try {
      const cards = await getFactoryDispatches(threadId);
      setData({ id: threadId, cards: Array.isArray(cards) ? cards : [], failed: false });
    } catch (e) {
      const failed = !(e instanceof ApiError && e.status === 404);
      setData((old) => ({ id: threadId, cards: old?.id === threadId ? old.cards : [], failed }));
    }
  }, [threadId]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `busy` và `session` chỉ để tải lại.
  useEffect(() => { void reload(); }, [reload, busy, session]);
  const mine = data?.id === threadId ? data : null;
  const watch = !!mine?.cards.some(open);
  useEffect(() => {
    if (!watch) return;
    const timer = window.setInterval(() => { if (!document.hidden) void reload(); }, POLL_MS);
    return () => window.clearInterval(timer);
  }, [watch, reload]);
  return { cards: mine?.cards ?? [], failed: !!mine?.failed, reload };
}
