import { useState } from "react";
import type { CreateWorkspaceInput, ThreadRow, WorkspaceInfo } from "../api";
import { IconPlus, IconSearch } from "../shared/icons";
import { vi } from "../shared/vi";
import { ArchivedSection, type ArchiveProps } from "./ArchivedSection";
import { ProjectTree } from "./ProjectTree";
import { SidebarFooter } from "./SidebarFooter";

export interface SidebarProps {
  open: boolean;
  onClose: () => void;
  workspaces: WorkspaceInfo[];
  threads: ThreadRow[];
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
  archive: ArchiveProps;
  onLoggedOut: () => void;
  onOpenProjectRoom?: (workspaceId: string) => void;
}

const SEARCH_KEY = /Mac|iPhone|iPad/.test(navigator.userAgent) ? "⌘K" : "Ctrl K";

const built = new Date(__BUILD_TIME__);
const two = (n: number) => String(n).padStart(2, "0");
const BUILT_AT = `Build ${two(built.getDate())}/${two(built.getMonth() + 1)} ${two(built.getHours())}:${two(built.getMinutes())}`;

export function Sidebar(p: SidebarProps) {
  const [query, setQuery] = useState("");
  const select = (id: string) => {
    p.onSelectThread(id);
    p.onClose();
  };
  const selectProject = (workspaceId: string) => {
    p.onSelectProject?.(workspaceId);
    p.onClose();
  };
  const createThread = (workspaceId: string | null) => {
    p.onCreateThread(workspaceId);
    p.onClose();
  };
  const unreadFirst = p.threads.find((t) => p.unreadIds?.has(t.id));
  return (
    <>
      <aside className={p.open ? "sidebar open" : "sidebar"}>
        <div className="sb-head">
          <div className="brand">
            <img src="/icon.svg" alt="" width={28} height={28} style={{ borderRadius: 8 }} />
            <span>
              {vi.app.name}
              <small>{vi.sidebar.tagline}</small>
            </span>
          </div>
          <span id="app-version" className="ver num" title={BUILT_AT}>{`v${__APP_VERSION__}`}</span>
        </div>
        <button type="button" id="new-thread" className="btn primary new-conv" onClick={() => createThread(null)}>
          <IconPlus />
          {vi.sidebar.newThread}
        </button>
        {unreadFirst && <button type="button" className="ctl unread-jump" onClick={() => select(unreadFirst.id)}>
          {vi.sidebar.unreadJump(p.unreadIds?.size ?? 0)}
        </button>}
        <label className="search">
          <IconSearch />
          <input
            id="sidebar-search"
            type="search"
            value={query}
            placeholder={vi.sidebar.searchShort}
            aria-label={vi.sidebar.search}
            onChange={(e) => setQuery(e.target.value)}
          />
          {!query && <kbd aria-hidden="true">{SEARCH_KEY}</kbd>}
        </label>
        <ProjectTree
          workspaces={p.workspaces}
          threads={p.threads}
          query={query}
          activeThreadId={p.activeThreadId}
          activeWorkspaceId={p.activeWorkspaceId}
          activeRunThreadId={p.activeRunThreadId}
          pinned={p.pinned}
          unreadIds={p.unreadIds}
          onSelectThread={select}
          onSelectProject={selectProject}
          onCreateThread={createThread}
          onCreateFactory={p.onCreateFactory}
          onRenameThread={p.onRenameThread}
          onDeleteThread={p.onDeleteThread}
          onCreateProject={p.onCreateProject}
          onUpdateProjectFolder={p.onUpdateProjectFolder}
          onDeleteProject={p.onDeleteProject}
          onTogglePin={p.onTogglePin}
          onArchiveThread={(id) => void p.archive.setArchived(id, true)}
          archived={p.archive.items}
          onOpenProjectRoom={p.onOpenProjectRoom && ((id) => { p.onOpenProjectRoom?.(id); p.onClose(); })}
        />
        <ArchivedSection {...p.archive} query={query} activeThreadId={p.activeThreadId} onSelectThread={select} />
        <SidebarFooter onLoggedOut={p.onLoggedOut} />
      </aside>
      <button type="button" className="scrim" aria-label={vi.sidebar.closeMenu} hidden={!p.open} onClick={p.onClose} />
    </>
  );
}
