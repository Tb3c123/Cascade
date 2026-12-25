// Hàm thuần cho các tiện ích gắn Project vào Teams Room.

/** Chỉ giữ tệp `.ai/*.html`; REPORT- đứng trước, rồi PLAN-, còn lại theo tên. */
export function filterReports(items: { path: string; is_dir: boolean }[]): string[] {
  const rank = (path: string) => {
    const name = path.slice(path.lastIndexOf("/") + 1).toUpperCase();
    return name.startsWith("REPORT-") ? 0 : name.startsWith("PLAN-") ? 1 : 2;
  };
  const paths = items.filter((i) => !i.is_dir && /(^|\/)\.ai\/.*\.html$/i.test(i.path)).map((i) => i.path);
  return [...new Set(paths)].sort((a, b) => rank(a) - rank(b) || a.localeCompare(b));
}

export const reportTitle = (path: string) => path.slice(path.lastIndexOf("/") + 1).replace(/\.html$/i, "");

/** Link chia sẻ máy chủ trả về dạng `/r/<token>` cần ghép địa chỉ máy này. */
export const shareLink = (url: string, origin: string) => (url.startsWith("/") ? `${origin}${url}` : url);

export const kanbanRef = (id: number) => `kanboard:#${id}`;

/** Thẻ Kanboard đã thành Issue: theo `external_ref`, hoặc tiêu đề `#<id> ` của việc cũ. */
export const hasKanbanTask = (tasks: { title: string; external_ref?: string }[], id: number) =>
  tasks.some((t) => t.external_ref === kanbanRef(id) || t.title.startsWith(`#${id} `));

export const kanbanTitle = (task: { id: number; title: string }) => `#${task.id} ${task.title}`.slice(0, 300);

/** Phòng đầu tiên gắn với Project (phòng Host đứng trước trong danh sách). */
export const roomForWorkspace = <T extends { localWorkspaceId?: string | null }>(rooms: T[], workspaceId: string) =>
  rooms.find((r) => r.localWorkspaceId === workspaceId);
