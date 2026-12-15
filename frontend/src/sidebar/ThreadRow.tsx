import { useState } from "react";
import type { ThreadRow } from "../api";
import { Modal } from "../shared/Modal";
import { relTime } from "../shared/format";
import { IconEdit, IconTrash } from "../shared/icons";
import { vi } from "../shared/vi";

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
}

export function ThreadItem(p: ThreadItemProps) {
  const { thread: t, active, isRunning, pinned, unread, onSelect, onRename, onDelete, onTogglePin } = p;
  const [hover, setHover] = useState(false);
  const [editing, setEditing] = useState(false);
  const [title, setTitle] = useState(t.title);
  const [confirm, setConfirm] = useState(false);
  const [cleanup, setCleanup] = useState(false);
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
  const iconBtn = "btn icon ghost proj-add";

  return (
    <div
      style={{ position: "relative" }}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      onFocus={() => setHover(true)}
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setHover(false);
      }}
    >
      {editing ? (
        <div className="thread">
          {unread && <span className={`dot c-${cli}`} aria-label={vi.sidebar.unread} />}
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
          {unread && <span className={`dot c-${cli}`} aria-label={vi.sidebar.unread} />}
          <span className="thread-name">{t.title}</span>
          {!hover && <span className="thread-time num">{relTime(t.updated_at)}</span>}
        </button>
      )}
      {hover && !editing && (
        <span style={{ position: "absolute", right: 2, top: 2, display: "flex" }}>
          {onTogglePin && (
            <button
              type="button"
              className={`${iconBtn}${pinned ? " pin-active" : ""}`}
              aria-label={pinned ? vi.sidebar.unpinThread : vi.sidebar.pinThread}
              title={pinned ? vi.sidebar.unpinThread : vi.sidebar.pinThread}
              onClick={() => onTogglePin(t.id)}
            >
              {pinned ? "★" : "☆"}
            </button>
          )}
          <button
            type="button"
            className={iconBtn}
            aria-label={vi.sidebar.renameThread}
            onClick={() => setEditing(true)}
          >
            <IconEdit />
          </button>
          <button
            type="button"
            className={iconBtn}
            aria-label={vi.sidebar.deleteThread}
            disabled={isRunning}
            onClick={() => setConfirm(true)}
          >
            <IconTrash />
          </button>
        </span>
      )}
      {confirm && (
        <Modal title={vi.sidebar.deleteThread} onClose={() => setConfirm(false)}>
          <p>{vi.sidebar.deleteConfirm}</p>
          <label className="field" style={{ flexDirection: "row", alignItems: "center" }}>
            <input type="checkbox" checked={cleanup} onChange={(e) => setCleanup(e.target.checked)} />
            {vi.sidebar.cleanupNative}
          </label>
          <button
            type="button"
            className="btn danger"
            style={{ width: "100%", height: 38 }}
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
