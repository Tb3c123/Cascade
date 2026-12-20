import { useCallback, useEffect, useState } from "react";

export interface ReviewNote {
  id: string;
  path: string;
  /** Khóa dòng cuối của vùng chọn (xem `lineKey`), để hiện ghi chú ngay dưới dòng đó. */
  anchor: string;
  label: string;
  code: string;
  body: string;
  sent: boolean;
  resolved: boolean;
}

const PREFIX = "cascade_review_notes:";

function load(key: string): ReviewNote[] {
  try {
    const raw = localStorage.getItem(PREFIX + key);
    return raw ? (JSON.parse(raw) as ReviewNote[]) : [];
  } catch {
    return [];
  }
}

/** Ghi chú review lưu theo chat (hoặc theo dự án khi chưa chọn chat), giữ lại sau khi tải lại trang. */
export function useReviewNotes(key: string) {
  const [notes, setNotes] = useState<ReviewNote[]>(() => load(key));
  useEffect(() => setNotes(load(key)), [key]);

  const commit = useCallback(
    (fn: (prev: ReviewNote[]) => ReviewNote[]) =>
      setNotes((prev) => {
        const next = fn(prev);
        try {
          if (next.length) localStorage.setItem(PREFIX + key, JSON.stringify(next));
          else localStorage.removeItem(PREFIX + key);
        } catch { /* hết chỗ lưu thì vẫn giữ trong phiên */ }
        return next;
      }),
    [key],
  );

  const add = (n: Omit<ReviewNote, "id" | "sent" | "resolved">) =>
    commit((p) => [...p, { ...n, id: `${Date.now()}-${p.length}`, sent: false, resolved: false }]);
  const update = (id: string, patch: Partial<ReviewNote>) =>
    commit((p) => p.map((n) => (n.id === id ? { ...n, ...patch } : n)));
  const remove = (id: string) => commit((p) => p.filter((n) => n.id !== id));
  const markSent = (ids: string[]) => commit((p) => p.map((n) => (ids.includes(n.id) ? { ...n, sent: true } : n)));
  const clearResolved = () => commit((p) => p.filter((n) => !n.resolved));
  const pending = notes.filter((n) => !n.sent && !n.resolved);
  return { notes, pending, add, update, remove, markSent, clearResolved };
}
