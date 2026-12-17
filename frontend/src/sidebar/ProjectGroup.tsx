import type { ReactNode } from "react";
import type { WorkspaceInfo } from "../api";
import { IconChevron, IconFolder, IconPlus } from "../shared/icons";
import { vi } from "../shared/vi";

export function ProjectGroup({
  ws,
  open,
  selected,
  count,
  running,
  onToggle,
  onSelect,
  onCreateThread,
  onDeleteProject,
  children,
}: {
  ws: WorkspaceInfo;
  open: boolean;
  selected: boolean;
  count: number;
  running: boolean;
  onToggle: () => void;
  onSelect: () => void;
  onCreateThread: () => void;
  onDeleteProject?: () => void;
  children: ReactNode;
}) {
  return (
    <div className="proj-group">
      <div
        className="proj-row"
        aria-current={selected || undefined}
        style={selected ? { background: "var(--hover)" } : undefined}
      >
        <button type="button" className="btn icon ghost" aria-label={ws.name} aria-expanded={open} onClick={onToggle}>
          <IconChevron style={{ transform: open ? "rotate(90deg)" : undefined }} />
        </button>
        <button type="button" className="proj-toggle" onClick={onSelect}>
          <IconFolder />
          <span>{ws.name}</span>
          {running && <i className="proj-run" role="img" aria-label={vi.sidebar.running} title={vi.sidebar.running} />}
          {count > 0 && <small className="proj-count num" title={vi.sidebar.threadCount(count)}>{count}</small>}
        </button>
        <button
          type="button"
          className="btn icon ghost proj-add"
          aria-label={`${vi.sidebar.newInProject}: ${ws.name}`}
          title={vi.sidebar.newInProject}
          onClick={onCreateThread}
        >
          <IconPlus />
        </button>
        {onDeleteProject && (
          <button
            type="button"
            className="btn icon ghost proj-add"
            aria-label={`${vi.sidebar.deleteProject}: ${ws.name}`}
            title={vi.sidebar.deleteProject}
            onClick={onDeleteProject}
          >
            ×
          </button>
        )}
      </div>
      {open && <div className="proj-items">{children}</div>}
    </div>
  );
}
