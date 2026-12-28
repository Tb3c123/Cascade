// Luật danh sách hội thoại ở Sidebar cá nhân (hàm thuần).
import type { ThreadRow } from "../api/types";

/** Hội thoại của Teams chỉ mở từ Teams, không nằm trong Sidebar cá nhân. */
export const isPersonalThread = (t: Pick<ThreadRow, "kind">) => t.kind !== "team_ping" && t.kind !== "team_issue";

/** Gộp chat ghim ngoài trang đầu vào danh sách, không trùng id. */
export function mergeThreads(items: ThreadRow[], pinned: ThreadRow[] = []): ThreadRow[] {
  const seen = new Set(items.map((t) => t.id));
  return [...items, ...pinned.filter((t) => !seen.has(t.id))].filter(isPersonalThread);
}

/** Đưa một hội thoại lên đầu. Ghim của hàng đã có chỉ đổi qua nút Ghim hoặc khi tải lại danh sách. */
export function upsertRow(old: ThreadRow[], thread: ThreadRow): ThreadRow[] {
  const prev = old.find((t) => t.id === thread.id);
  if (!isPersonalThread(thread)) return prev ? old.filter((t) => t !== prev) : old;
  const next = {
    ...thread,
    has_active_run: thread.has_active_run ?? prev?.has_active_run,
    pinned_at: prev ? prev.pinned_at : thread.pinned_at,
  };
  let rest = old.filter((t) => t !== prev);
  // Chat tiếp nối vừa tạo đã nhận ghim từ chat cha (máy chủ chuyển ghim sang chat mới).
  if (!prev && next.pinned_at) rest = rest.map((t) => (t.id === next.parent_thread_id ? { ...t, pinned_at: null } : t));
  return [next, ...rest];
}
