import type { ReactNode } from "react";
import type { WorkspaceInfo } from "../api";
import { IconChevron, IconFolder } from "../shared/icons";
import { vi } from "../shared/vi";
import { ProjectMenu } from "./ProjectMenu";

export function ProjectGroup({
  ws,
  open,
  selected,
  count,
  running,
  unread = 0,
  onToggle,
  onSelect,
  onCreateThread,
  onEditFolder,
  onDeleteProject,
  onOpenRoom,
  children,
}: {
  ws: WorkspaceInfo;
  open: boolean;
  selected: boolean;
  count: number;
  running: boolean;
  /** Số chat chưa đọc, chỉ hiện khi nhóm đang thu gọn. */
  unread?: number;
  onToggle: () => void;
  onSelect: () => void;
  onCreateThread: () => void;
  onEditFolder?: () => void;
  onDeleteProject?: () => void;
  onOpenRoom?: () => void;
  children: ReactNode;
}) {
  return (
    <div className="proj-group">
      <div className="proj-row" aria-current={selected || undefined}>
        <button type="button" className="btn icon ghost" aria-label={ws.name} aria-expanded={open} onClick={onToggle}>
          <IconChevron style={{ transform: open ? "rotate(90deg)" : undefined }} />
        </button>
        <button type="button" className="proj-toggle" title={ws.dir} onClick={onSelect}>
          <IconFolder />
          <span>{ws.name}</span>
          {!open && unread > 0 && <b className="proj-unread" title={vi.sidebar.unread}>{unread}</b>}
          {running && <i className="proj-run" role="img" aria-label={vi.sidebar.running} title={vi.sidebar.running} />}
        </button>
        <ProjectMenu name={ws.name} count={count} onCreateThread={onCreateThread} onEditFolder={onEditFolder} onDeleteProject={onDeleteProject} onOpenRoom={onOpenRoom} />
      </div>
      {open && <div className="proj-items">{children}</div>}
    </div>
  );
}
