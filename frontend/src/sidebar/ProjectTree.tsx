import { type CSSProperties, useState } from "react";
import type { CreateWorkspaceInput, ThreadRow, WorkspaceInfo } from "../api";
import { IconChevron, IconPlus } from "../shared/icons";
import { vi } from "../shared/vi";
import { LinkFolderModal } from "./FolderPickerModal";
import { LaneList } from "./LaneList";
import { ProjectGroup } from "./ProjectGroup";
import { CreateProjectModal, DeleteProjectModal } from "./ProjectModals";
import { ThreadItem } from "./ThreadRow";
import { isFreeThread } from "./threadList";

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
  onCreateFactory?: (workspaceId: string) => void;
  onRenameThread: (id: string, title: string) => Promise<void>;
  onDeleteThread: (id: string, cleanupNative: boolean) => Promise<void>;
  onCreateProject?: (input: CreateWorkspaceInput) => Promise<void>;
  onUpdateProjectFolder?: (id: string, path: string, name?: string) => Promise<void>;
  onDeleteProject?: (id: string, deleteFiles: boolean) => Promise<void>;
  onTogglePin?: (id: string) => void;
  onArchiveThread?: (id: string) => void;
  /** Chat đã cất, chỉ để báo số lượng khi xóa dự án. */
  archived?: ThreadRow[];
  onOpenProjectRoom?: (workspaceId: string) => void;
}

export function ProjectTree(p: ProjectTreeProps) {
  const [creating, setCreating] = useState(false);
  const [editingProj, setEditingProj] = useState<WorkspaceInfo | null>(null);
  const [deletingProj, setDeletingProj] = useState<WorkspaceInfo | null>(null);
  const projectCollapse = useState<Record<string, boolean>>({});
  const searchCollapse = useState<Record<string, boolean>>({});
  const q = p.query.trim().toLowerCase();
  const [collapsed, setCollapsed] = q ? searchCollapse : projectCollapse;
  const hit = (t: ThreadRow) => t.title.toLowerCase().includes(q);
  const isRunning = (t: ThreadRow) => t.id === p.activeRunThreadId || !!t.has_active_run;
  const row = (t: ThreadRow) => (
    <ThreadItem key={t.id} thread={t} active={t.id === p.activeThreadId} isRunning={isRunning(t)}
      pinned={p.pinned?.has(t.id)} unread={p.unreadIds?.has(t.id)} onSelect={p.onSelectThread}
      onRename={p.onRenameThread} onDelete={p.onDeleteThread} onTogglePin={p.onTogglePin} onArchive={p.onArchiveThread} />
  );
  const free = p.threads.filter((t) => isFreeThread(t) && hit(t));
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
  const group = ({ ws, items }: (typeof groups)[number]) => {
    const open = !collapsed[ws.id];
    const selected = ws.id === p.activeWorkspaceId && !p.activeThreadId;
    return (
      <ProjectGroup
        key={ws.id}
        ws={ws}
        open={open}
        selected={selected}
        count={items.length}
        running={items.some(isRunning)}
        unread={items.filter((t) => p.unreadIds?.has(t.id)).length}
        onToggle={() => setCollapsed((c) => ({ ...c, [ws.id]: !c[ws.id] }))}
        onSelect={() => {
          if (!open) setCollapsed((c) => ({ ...c, [ws.id]: false }));
          p.onSelectProject?.(ws.id);
        }}
        onCreateThread={() => p.onCreateThread(ws.id)}
        onOpenRoom={p.onOpenProjectRoom && (() => p.onOpenProjectRoom?.(ws.id))}
        onEditFolder={ws.kind !== "system" && p.onUpdateProjectFolder ? () => setEditingProj(ws) : undefined}
        onDeleteProject={ws.kind !== "system" && p.onDeleteProject ? () => setDeletingProj(ws) : undefined}
      >
        <LaneList items={items} row={row} searching={!!q} onCreateChat={() => p.onCreateThread(ws.id)}
          onCreateFactory={p.onCreateFactory && (() => p.onCreateFactory?.(ws.id))} />
      </ProjectGroup>
    );
  };
  const system = groups.filter((g) => g.ws.kind === "system");
  return (
    <div className="sb-lists">
      <div className="thread-list">
        {pinnedThreads.length > 0 && (
          <section>
            <div className="sec-head">
              <span>{vi.sidebar.pinnedGroup}</span>
            </div>
            {pinnedThreads.map(row)}
          </section>
        )}
        {system.length > 0 && (
          <section>
            <div className="sec-head"><span>{vi.sidebar.systemGroup}</span></div>
            {system.map(group)}
          </section>
        )}
        <div className="sec-head">
          <span>{vi.sidebar.projects}</span>
          <div style={{ display: "flex", gap: 2 }}>
            {p.onCreateProject && (
              <button type="button" className="btn icon ghost" aria-label={vi.sidebar.newProject} title={vi.sidebar.newProject} onClick={() => setCreating(true)}>
                <IconPlus />
              </button>
            )}
        <button type="button" className="btn icon ghost" aria-label={toggleLabel} title={toggleLabel} onClick={toggleAll}>
          <IconChevron style={{ transform: allCollapsed ? undefined : "rotate(90deg)" }} />
        </button>
          </div>
        </div>
        {groups.filter((g) => g.ws.kind !== "system").map(group)}
        {q && free.length === 0 && groups.length === 0 && <div className="empty">{vi.sidebar.emptySearch}</div>}
      </div>
      {(free.length > 0 || !q) && (
        <section className="free-list" style={{ "--rows": Math.max(free.length, 1) } as CSSProperties}>
          <div className="sec-head">
            <span>{vi.sidebar.freeGroup}</span>
          </div>
          {free.map(row)}
          {free.length === 0 && <div className="free-empty">{vi.sidebar.emptyThreads}</div>}
        </section>
      )}
      {creating && p.onCreateProject && (
        <CreateProjectModal onClose={() => setCreating(false)} onCreate={p.onCreateProject} />
      )}
      {editingProj && p.onUpdateProjectFolder && (
        <LinkFolderModal workspace={editingProj} onClose={() => setEditingProj(null)} onSave={p.onUpdateProjectFolder} />
      )}
      {deletingProj && p.onDeleteProject && (
        <DeleteProjectModal workspace={deletingProj} archivedCount={p.archived?.filter((t) => t.workspace_id === deletingProj.id).length} onClose={() => setDeletingProj(null)} onDelete={p.onDeleteProject} />
      )}
    </div>
  );
}
