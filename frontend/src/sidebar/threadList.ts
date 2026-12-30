// Luật danh sách hội thoại ở Sidebar cá nhân (hàm thuần).
import type { ThreadRow, WorkspaceInfo } from "../api/types";

/** Bỏ mục "Toàn Workspace"; chat ngoài dự án đã có nhóm Hội thoại. */
export const visibleWorkspaces = (list: WorkspaceInfo[]) => list.filter((w) => w.id !== "__root__");
/** Chat tự do, kể cả chat cũ từng gắn với "Toàn Workspace". */
export const isFreeThread = (t: Pick<ThreadRow, "workspace_id">) => t.workspace_id === null || t.workspace_id === "__root__";

/** Hội thoại của Teams chỉ mở từ Teams, không nằm trong Sidebar cá nhân. */
export const isPersonalThread = (t: Pick<ThreadRow, "kind">) => t.kind !== "team_ping" && t.kind !== "team_issue";

/** Hai nhóm trong mỗi dự án: phòng Trao đổi và Thread Factory, giữ nguyên thứ tự. */
export const splitLanes = <T extends Pick<ThreadRow, "workflow">>(items: T[]) => ({
  chat: items.filter((t) => t.workflow !== "factory"),
  factory: items.filter((t) => t.workflow === "factory"),
});

/** Gộp chat ghim ngoài trang đầu vào danh sách, không trùng id. */
export function mergeThreads(items: ThreadRow[], pinned: ThreadRow[] = []): ThreadRow[] {
  const seen = new Set(items.map((t) => t.id));
  return [...items, ...pinned.filter((t) => !seen.has(t.id))].filter((t) => isPersonalThread(t) && t.archived_at == null);
}

/** Đưa một hội thoại lên đầu. Ghim của hàng đã có chỉ đổi qua nút Ghim hoặc khi tải lại danh sách. */
export function upsertRow(old: ThreadRow[], thread: ThreadRow): ThreadRow[] {
  const prev = old.find((t) => t.id === thread.id);
  // Đang mở xem chat đã cất thì không kéo nó về danh sách chính.
  if (!isPersonalThread(thread) || thread.archived_at != null) return prev ? old.filter((t) => t !== prev) : old;
  const next = {
    ...thread,
    has_active_run: thread.has_active_run ?? prev?.has_active_run,
    pinned_at: prev ? prev.pinned_at : thread.pinned_at,
    // Chỉ danh sách mới kèm nhãn Factory: phản hồi đọc/sửa một chat thì giữ nhãn đang có.
    factory_badge: thread.factory_badge ?? prev?.factory_badge,
    // Phản hồi sửa/đọc một chat không kèm `run_info`: giữ đồng hồ tới lần tải danh sách kế tiếp.
    run_info: thread.run_info ?? (thread.has_active_run === false ? undefined : prev?.run_info),
  };
  let rest = old.filter((t) => t !== prev);
  // Chat tiếp nối vừa tạo đã nhận ghim từ chat cha (máy chủ chuyển ghim sang chat mới).
  if (!prev && next.pinned_at) rest = rest.map((t) => (t.id === next.parent_thread_id ? { ...t, pinned_at: null } : t));
  return [next, ...rest];
}
