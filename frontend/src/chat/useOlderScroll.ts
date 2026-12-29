import { type RefObject, useLayoutEffect, useRef } from "react";
import type { MessageRow } from "../api/types";

/** Giữ nguyên chỗ đang đọc khi trang cũ được chèn lên đầu: bù đúng phần `scrollHeight` tăng thêm. */
export function useOlderScroll(box: RefObject<HTMLDivElement>, messages: MessageRow[], onKept: (top: number) => void) {
  const first = messages[0];
  const shown = useRef(first);
  const snapshot = useRef<{ height: number; top: number } | null>(null);
  const before = shown.current;
  // Lúc dựng khung DOM còn là bản cũ: chụp lại trước khi React chèn tin.
  if (box.current && before && first && before.thread_id === first.thread_id && first.seq < before.seq) {
    snapshot.current = { height: box.current.scrollHeight, top: box.current.scrollTop };
  }
  useLayoutEffect(() => {
    shown.current = first;
    const kept = snapshot.current;
    const el = box.current;
    if (!kept || !el) return;
    snapshot.current = null;
    el.scrollTop = kept.top + (el.scrollHeight - kept.height);
    onKept(el.scrollTop);
  });
}
