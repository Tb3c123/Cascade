import { useSyncExternalStore } from "react";
import { serverNow } from "./observability";

// Một bộ đếm 1 giây dùng chung: chỉ chạy khi còn nơi nào đang đếm.
const listeners = new Set<() => void>();
let timer: ReturnType<typeof setInterval> | undefined;

function subscribe(cb: () => void) {
  listeners.add(cb);
  timer ??= setInterval(() => { for (const fn of listeners) fn(); }, 1000);
  return () => {
    listeners.delete(cb);
    if (!listeners.size) { clearInterval(timer); timer = undefined; }
  };
}
const idle = () => () => {};
const snapshot = () => serverNow();

/** Giờ máy chủ (giây), tự cập nhật mỗi giây khi `active`. */
export const useClock = (active: boolean) => useSyncExternalStore(active ? subscribe : idle, snapshot, snapshot);
