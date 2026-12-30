import { useState } from "react";
import type { ThreadRow } from "../api";
import { FactoryPill } from "../factory/FactoryPill";
import { Modal } from "../shared/Modal";
import { IconArchive } from "../shared/icons";
import { relTime } from "../shared/format";
import { RunTimer } from "../shared/RunTimer";
import { vi } from "../shared/vi";
import { ThreadMenu } from "./ThreadMenu";

export interface ThreadItemProps {
  thread: ThreadRow;
  active: boolean;
  isRunning: boolean;
  pinned?: boolean;
  unread?: boolean;
  onSelect: (id: string) => void;
  onRename: (id: string, title: string) => Promise<void>;
  onDelete: (id: string, cleanupNative: boolean) => Promise<void>;
  onTogglePin?: (id: string) => void;
  onArchive?: (id: string) => void;
}

export function ThreadItem(p: ThreadItemProps) {
  const { thread: t, active, isRunning, pinned, unread, onSelect, onRename, onDelete, onTogglePin } = p;
  const [hover, setHover] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const [editing, setEditing] = useState(false);
  const [title, setTitle] = useState(t.title);
  const [confirm, setConfirm] = useState(false);
  const [cleanup, setCleanup] = useState(true);
  const [busy, setBusy] = useState(false);
  const cli = t.preferred_cli === "auto" ? "agy" : t.preferred_cli;

  const commit = async () => {
    const next = title.trim();
    setEditing(false);
    if (next && next !== t.title) await onRename(t.id, next).catch(() => setTitle(t.title));
    else setTitle(t.title);
  };
  const doDelete = async () => {
    setBusy(true);
    try {
      await onDelete(t.id, cleanup);
      setConfirm(false);
    } finally {
      setBusy(false);
    }
  };
  const showMore = (hover || menuOpen) && !editing;

  return (
    <div
      className={`thread-item${active ? " active" : ""}`}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      onFocus={() => setHover(true)}
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setHover(false);
      }}
    >
      {editing ? (
        <div className="thread">
          <input
            className="thread-name"
            style={{ border: 0, background: "none", outline: "1px solid var(--border-strong)", borderRadius: 4 }}
            value={title}
            aria-label={vi.sidebar.renameThread}
            // biome-ignore lint/a11y/noAutofocus: focus chủ ý khi đổi tên
            autoFocus
            onChange={(e) => setTitle(e.target.value)}
            onBlur={commit}
            onKeyDown={(e) => {
              if (e.key === "Enter") void commit();
              if (e.key === "Escape") {
                setTitle(t.title);
                setEditing(false);
              }
            }}
          />
        </div>
      ) : (
        <button
          type="button"
          className="thread"
          aria-current={active ? "true" : undefined}
          onClick={() => onSelect(t.id)}
        >
          <span className="thread-name">{t.title}{t.worktree_branch && <small className="thread-branch" title={t.worktree_branch}>⎇ {t.worktree_branch}</small>}{t.workflow === "factory" && t.factory_badge && <FactoryPill badge={t.factory_badge} />}</span>
          {unread && <span className={`dot c-${cli}`} aria-label={vi.sidebar.unread} />}
          {isRunning && t.run_info ? <RunTimer info={t.run_info} /> : !showMore &&
            (isRunning ? (
              <span className={`thread-loading c-${cli}`} aria-label={vi.sidebar.running}>
                <i />
                <i />
                <i />
              </span>
            ) : (
              <span className="thread-time num">{relTime(t.updated_at)}</span>
            ))}
        </button>
      )}
      {p.onArchive && !editing && (
        <button type="button" className="btn icon ghost thread-archive" aria-label={`${vi.sidebar.archive}: ${t.title}`}
          title={vi.sidebar.archive} disabled={isRunning} onClick={() => p.onArchive?.(t.id)}>
          <IconArchive />
        </button>
      )}
      {showMore && (
        <ThreadMenu
          pinned={pinned}
          isRunning={isRunning}
          onTogglePin={onTogglePin ? () => onTogglePin(t.id) : undefined}
          onRename={() => setEditing(true)}
          onDelete={() => setConfirm(true)}
          onOpenChange={setMenuOpen}
        />
      )}
      {confirm && (
        <Modal title={vi.sidebar.deleteThread} onClose={() => setConfirm(false)}>
          <p>{vi.sidebar.deleteConfirm}</p>
          {t.worktree_branch && <p className="dim">{vi.worktree.deleteNote(t.worktree_branch)}</p>}
          <label className="field" style={{ flexDirection: "row", alignItems: "center" }}>
            <input type="checkbox" checked={cleanup} onChange={(e) => setCleanup(e.target.checked)} />
            {vi.sidebar.cleanupNative}
          </label>
          <button
            type="button"
            className="btn danger"
            style={{ width: "100%", height: 38 }}
            aria-busy={busy}
            disabled={busy || isRunning}
            onClick={doDelete}
          >
            {vi.app.delete}
          </button>
        </Modal>
      )}
    </div>
  );
}
