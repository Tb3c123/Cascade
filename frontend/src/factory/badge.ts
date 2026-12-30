// Nhãn trạng thái Factory cho Sidebar và thẻ ngược (hàm thuần + một bộ nghe kho ảnh chụp).
import type { ThreadRow } from "../api/types";
import type { ThreadFactoryBadge } from "./dispatchTypes";
import { readFactory, subscribe } from "./store";
import { fx } from "./text";
import type { FactorySnapshot } from "./types";

export const badgeLabel = (b: ThreadFactoryBadge) =>
  b.status === "active" ? fx.badge.active(Math.max(1, b.round), b.max_rounds) : fx.badge[b.status];

export const badgeOf = (f: FactorySnapshot): ThreadFactoryBadge => ({
  status: f.status, gate: f.gate, round: Math.max(1, f.round), max_rounds: f.max_rounds,
  running_count: f.steps.filter((s) => s.status === "running").length,
});

/** Ghi nhãn mới vào các Thread Factory có ảnh chụp chưa áp dụng; không đổi gì thì trả nguyên mảng. */
export function applyBadges(rows: ThreadRow[], read: (id: string) => FactorySnapshot | null, seen: WeakSet<FactorySnapshot>): ThreadRow[] {
  let changed = false;
  const next = rows.map((t) => {
    const snap = t.workflow === "factory" ? read(t.id) : null;
    if (!snap || seen.has(snap)) return t;
    seen.add(snap);
    const badge = badgeOf(snap);
    if (JSON.stringify(badge) === JSON.stringify(t.factory_badge)) return t;
    changed = true;
    return { ...t, factory_badge: badge };
  });
  return changed ? next : rows;
}

export function watchBadges(update: (fn: (rows: ThreadRow[]) => ThreadRow[]) => void) {
  const seen = new WeakSet<FactorySnapshot>();
  // `seen` đổi trong lúc cập nhật nên chỉ tính một lần cho mỗi lần phát.
  return subscribe(() => {
    let done: { from: ThreadRow[]; to: ThreadRow[] } | null = null;
    update((rows) => {
      if (done?.from !== rows) done = { from: rows, to: applyBadges(rows, readFactory, seen) };
      return done.to;
    });
  });
}
