import { mergeSnapshot } from "./model";
import type { FactorySnapshot } from "./types";

// Một kho nhỏ theo thread: SSE, REST và thao tác trên Dock cùng ghi vào đây.
const snapshots = new Map<string, FactorySnapshot | null>();
const listeners = new Set<() => void>();
const emit = () => { for (const fn of listeners) fn(); };

export function subscribe(cb: () => void) {
  listeners.add(cb);
  return () => { listeners.delete(cb); };
}

export const readFactory = (threadId: string | null) => (threadId ? snapshots.get(threadId) ?? null : null);

export function publishFactory(next?: FactorySnapshot | null) {
  if (!next) return;
  const prev = readFactory(next.thread_id);
  const merged = mergeSnapshot(prev, next);
  if (merged === prev) return;
  snapshots.set(next.thread_id, merged);
  emit();
}

/** REST trả `null`: chỉ xóa nếu từ lúc gọi chưa có ảnh chụp nào mới hơn tới qua SSE. */
export function clearFactory(threadId: string, before: FactorySnapshot | null) {
  if (!before || readFactory(threadId) !== before) return;
  snapshots.set(threadId, null);
  emit();
}

export const isFactoryWorker = (workerId: string) =>
  [...snapshots.values()].some((f) => f?.steps.some((s) => s.worker_id === workerId));
