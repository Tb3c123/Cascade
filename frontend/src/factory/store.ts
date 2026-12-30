import { mergeSnapshot } from "./model";
import type { FactorySnapshot } from "./types";

// Một kho nhỏ theo thread: SSE, REST và thao tác trên Dock cùng ghi vào đây.
const snapshots = new Map<string, FactorySnapshot | null>();
const listeners = new Set<() => void>();
/** Báo cho nơi đang nghe vẽ lại (ảnh chụp mới, hoặc Dock vừa bị ẩn). */
export const emit = () => { for (const fn of listeners) fn(); };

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
  // Phiên đã chuyển sang Thread Factory: đóng Dock đề xuất còn lại ở phòng nguồn.
  const from = next.source_thread_id;
  if (from && from !== next.thread_id && readFactory(from)?.session_id === next.session_id) snapshots.set(from, null);
  snapshots.set(next.thread_id, merged);
  emit();
}

/** REST trả `null`: chỉ xóa nếu từ lúc gọi chưa có ảnh chụp nào mới hơn tới qua SSE. */
export function clearFactory(threadId: string, before: FactorySnapshot | null) {
  if (!before || readFactory(threadId) !== before) return;
  snapshots.set(threadId, null);
  emit();
}

/** Phòng nguồn vừa điều lệnh xong: bỏ ảnh chụp đề xuất của nó. */
export function dropFactory(threadId: string) {
  snapshots.set(threadId, null);
  emit();
}
