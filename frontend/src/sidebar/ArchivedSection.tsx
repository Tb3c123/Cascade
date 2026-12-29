import { useState } from "react";
import type { ThreadRow } from "../api/types";
import { IconChevron } from "../shared/icons";
import { vi } from "../shared/vi";

export interface ArchiveProps {
  items: ThreadRow[];
  hasMore: boolean;
  loadMore: () => void;
  setArchived: (id: string, archived: boolean) => unknown;
}

type Props = ArchiveProps & { query: string; activeThreadId: string | null; onSelectThread: (id: string) => void };

/** Mục thu gọn "Đã cất" ở cuối Sidebar. */
export function ArchivedSection({ items, hasMore, loadMore, setArchived, query, activeThreadId, onSelectThread }: Props) {
  const [open, setOpen] = useState(false);
  if (items.length === 0) return null;
  const q = query.trim().toLowerCase();
  const shown = items.filter((t) => t.title.toLowerCase().includes(q));
  return (
    <section className="archived">
      <button type="button" className="archived-head" aria-expanded={open} onClick={() => setOpen(!open)}>
        <IconChevron style={{ transform: open ? "rotate(90deg)" : undefined }} />
        <span>{vi.sidebar.archivedGroup(`${items.length}${hasMore ? "+" : ""}`)}</span>
      </button>
      {open && (
        <div className="archived-list">
          {shown.map((t) => (
            <div key={t.id} className={`thread-item${t.id === activeThreadId ? " active" : ""}`}>
              <button type="button" className="thread" aria-current={t.id === activeThreadId ? "true" : undefined} onClick={() => onSelectThread(t.id)}>
                <span className="thread-name">{t.title}</span>
                {t.worktree_branch && <small className="archived-branch" title={t.worktree_branch}>{vi.sidebar.ownBranch}</small>}
              </button>
              <button type="button" className="btn ghost archived-restore" onClick={() => void setArchived(t.id, false)}>
                {vi.sidebar.unarchive}
              </button>
            </div>
          ))}
          {q && shown.length === 0 && <div className="free-empty">{vi.sidebar.emptySearch}</div>}
          {hasMore && <button type="button" className="btn ghost" onClick={loadMore}>{vi.sidebar.loadMore}</button>}
        </div>
      )}
    </section>
  );
}
