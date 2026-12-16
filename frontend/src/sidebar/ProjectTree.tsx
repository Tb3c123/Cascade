import { useState } from "react";
import type { ThreadRow, WorkspaceInfo } from "../api";
import { IconChevron, IconFolder, IconPlus } from "../shared/icons";
import { vi } from "../shared/vi";
import { ThreadItem } from "./ThreadRow";

export interface ProjectTreeProps {
  workspaces: WorkspaceInfo[];
  threads: ThreadRow[];
  query: string;
  activeThreadId: string | null;
  activeWorkspaceId?: string | null;
  activeRunThreadId: string | null;
  pinned?: Set<string>;
  unreadIds?: Set<string>;
  onSelectThread: (id: string) => void;
  onSelectProject?: (workspaceId: string) => void;
  onCreateThread: (workspaceId: string | null) => void;
  onRenameThread: (id: string, title: string) => Promise<void>;
  onDeleteThread: (id: string, cleanupNative: boolean) => Promise<void>;
  onTogglePin?: (id: string) => void;
}

export function ProjectTree(p: ProjectTreeProps) {
  const projectCollapse = useState<Record<string, boolean>>({});
  const searchCollapse = useState<Record<string, boolean>>({});
  const q = p.query.trim().toLowerCase();
  const [collapsed, setCollapsed] = q ? searchCollapse : projectCollapse;
  const hit = (t: ThreadRow) => t.title.toLowerCase().includes(q);
  const row = (t: ThreadRow) => (
    <ThreadItem
      key={t.id}
      thread={t}
      active={t.id === p.activeThreadId}
      isRunning={t.id === p.activeRunThreadId || !!t.has_active_run}
      pinned={p.pinned?.has(t.id)}
      unread={p.unreadIds?.has(t.id)}
      onSelect={p.onSelectThread}
      onRename={p.onRenameThread}
      onDelete={p.onDeleteThread}
      onTogglePin={p.onTogglePin}
    />
  );
  const free = p.threads.filter((t) => t.workspace_id === null && hit(t));
  const groups = p.workspaces
    .map((ws) => {
      const all = p.threads.filter((t) => t.workspace_id === ws.id);
      const nameHit = ws.name.toLowerCase().includes(q);
      return { ws, items: nameHit ? all : all.filter(hit), nameHit };
    })
    .filter((g) => !q || g.nameHit || g.items.length > 0);
  const allCollapsed = groups.length > 0 && groups.every((g) => collapsed[g.ws.id]);
  const toggleAll = () => setCollapsed(Object.fromEntries(p.workspaces.map((w) => [w.id, !allCollapsed])));
  const toggleLabel = allCollapsed ? vi.sidebar.expandAll : vi.sidebar.collapseAll;

  const pinnedThreads = p.pinned?.size ? p.threads.filter((t) => p.pinned?.has(t.id) && hit(t)) : [];
  return (
    <div className="thread-list">
      {pinnedThreads.length > 0 && (
        <section>
          <div className="sec-head">
            <span>{vi.sidebar.pinnedGroup}</span>
          </div>
          {pinnedThreads.map(row)}
        </section>
      )}
      {free.length > 0 && (
        <section>
          <div className="sec-head">
            <span>{vi.sidebar.freeGroup}</span>
          </div>
          {free.map(row)}
        </section>
      )}
      <div className="sec-head">
        <span>{vi.sidebar.projects}</span>
        <button
          type="button"
          className="btn icon ghost"
          aria-label={toggleLabel}
          title={toggleLabel}
          onClick={toggleAll}
        >
          <IconChevron style={{ transform: allCollapsed ? undefined : "rotate(90deg)" }} />
        </button>
      </div>
      {groups.map(({ ws, items }) => {
        const open = !collapsed[ws.id];
        const selected = ws.id === p.activeWorkspaceId && !p.activeThreadId;
        return (
          <div className="proj-group" key={ws.id}>
            <div
              className="proj-row"
              aria-current={selected || undefined}
              style={selected ? { background: "var(--hover)" } : undefined}
            >
              <button
                type="button"
                className="btn icon ghost"
                aria-label={ws.name}
                aria-expanded={open}
                onClick={() => setCollapsed((c) => ({ ...c, [ws.id]: !c[ws.id] }))}
              >
                <IconChevron style={{ transform: open ? "rotate(90deg)" : undefined }} />
              </button>
              <button
                type="button"
                className="proj-toggle"
                onClick={() => {
                  if (!open) setCollapsed((c) => ({ ...c, [ws.id]: false }));
                  p.onSelectProject?.(ws.id);
                }}
              >
                <IconFolder />
                <span>{ws.name}</span>
              </button>
              <button
                type="button"
                className="btn icon ghost proj-add"
                aria-label={`${vi.sidebar.newInProject}: ${ws.name}`}
                title={vi.sidebar.newInProject}
                onClick={() => p.onCreateThread(ws.id)}
              >
                <IconPlus />
              </button>
            </div>
            {open && <div className="proj-items">{items.map(row)}</div>}
          </div>
        );
      })}
      {q && free.length === 0 && groups.length === 0 && <div className="empty">{vi.sidebar.emptySearch}</div>}
      {!q && p.threads.length === 0 && <div className="empty">{vi.sidebar.emptyThreads}</div>}
    </div>
  );
}
