// Lọc và giới hạn thẻ để cột không phình khi bảng có hàng trăm việc.
import type { KanboardBoardResp, KanboardTask } from "../api/types";

export type BoardFilter = "all" | "noRelease" | "crew";
export type CrewSummary = NonNullable<KanboardBoardResp["crew_summaries"]>[string];
export const CLOSED_LIMIT = 10;

const CLOSED = new Set(["done", "xong", "cancel", "canceled", "cancelled", "hủy", "huỷ"]);
const norm = (text: string) => text.normalize("NFC").trim().toLowerCase();

export const isClosedColumn = (title: string) => CLOSED.has(norm(title));

export function filterTasks(tasks: KanboardTask[], query: string, filter: BoardFilter, crews: Record<string, CrewSummary> = {}) {
  const q = norm(query);
  const id = /^#\d+$/.test(q) ? q.slice(1) : null;
  return tasks.filter((t) => {
    if (filter === "noRelease" && norm(t.title).includes("phát hành v")) return false;
    if (filter === "crew" && !crews[String(t.id)]) return false;
    if (id !== null) return String(t.id).startsWith(id);
    return !q || norm(t.title).includes(q) || String(t.id) === q;
  });
}

/** Cột đã đóng: thẻ mới sửa lên trước, chỉ hiện `CLOSED_LIMIT` thẻ nếu chưa mở rộng. */
export function limitColumn(tasks: KanboardTask[], closed: boolean, expanded: boolean) {
  if (!closed) return { shown: tasks, hidden: 0 };
  const sorted = [...tasks].sort((a, b) => Number(b.date_modification ?? 0) - Number(a.date_modification ?? 0) || b.id - a.id);
  const shown = expanded ? sorted : sorted.slice(0, CLOSED_LIMIT);
  return { shown, hidden: sorted.length - shown.length };
}
