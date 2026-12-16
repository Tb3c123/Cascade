import { useEffect, useState } from "react";
import { type CliName, type NativeSessionItem, listNativeSessions } from "../api";
import { Modal } from "../shared/Modal";
import { cliLabel, relTime } from "../shared/format";
import { vi } from "../shared/vi";

export interface AttachSessionModalProps {
  workspaceId?: string | null;
  onClose: () => void;
  onAttachSession: (cli: CliName, nativeId: string) => Promise<void>;
}

const CLIS: CliName[] = ["agy", "claude", "codex"];

export function AttachSessionModal({ workspaceId, onClose, onAttachSession }: AttachSessionModalProps) {
  const [items, setItems] = useState<NativeSessionItem[] | null>(null);
  const [cli, setCli] = useState<CliName>("agy");
  const [showAll, setShowAll] = useState(false);
  const [query, setQuery] = useState("");
  const [error, setError] = useState(false);
  const [busyId, setBusyId] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    listNativeSessions().then(
      (r) => alive && setItems(r),
      () => {
        if (alive) {
          setItems([]);
          setError(true);
        }
      },
    );
    return () => {
      alive = false;
    };
  }, []);

  const q = query.trim().toLowerCase();
  const shown = (items ?? []).filter(
    (s) =>
      s.cli === cli &&
      (!workspaceId || showAll || s.workspace_id === workspaceId) &&
      (!q || s.title.toLowerCase().includes(q) || s.native_id.toLowerCase().includes(q)),
  );

  const attach = async (s: NativeSessionItem) => {
    setBusyId(s.native_id);
    setError(false);
    try {
      await onAttachSession(s.cli, s.native_id);
      onClose();
    } catch {
      setError(true);
      setBusyId(null);
    }
  };

  return (
    <Modal id="attach-session-modal" title={vi.context.attachSession} titleId="attach-title" onClose={onClose}>
      <div className="seg" role="radiogroup" aria-label={vi.composer.cli} style={{ marginBottom: 10 }}>
        {CLIS.map((c) => (
          <button key={c} type="button" role="radio" aria-checked={cli === c} onClick={() => setCli(c)}>
            <span className={`dot c-${c}`} />
            {cliLabel(c)}
          </button>
        ))}
      </div>
      {workspaceId && (
        <label className="ctl" style={{ marginBottom: 8 }}>
          <select
            aria-label="Phạm vi phiên CLI"
            value={showAll ? "all" : "project"}
            onChange={(e) => setShowAll(e.target.value === "all")}
          >
            <option value="project">Dự án hiện tại</option>
            <option value="all">Tất cả</option>
          </select>
        </label>
      )}
      <label className="field" style={{ marginBottom: 8 }}>
        <input
          type="search"
          value={query}
          aria-label={vi.context.sessions}
          placeholder={vi.sidebar.search}
          onChange={(e) => setQuery(e.target.value)}
        />
      </label>
      <div style={{ maxHeight: 280, overflowY: "auto", display: "flex", flexDirection: "column", gap: 1 }}>
        {items === null && <div className="empty">{vi.app.loading}</div>}
        {items !== null && shown.length === 0 && <div className="empty">{vi.sidebar.emptySearch}</div>}
        {shown.map((s) => (
          <button
            key={s.native_id}
            type="button"
            className="thread"
            aria-busy={busyId === s.native_id}
            disabled={busyId !== null}
            onClick={() => attach(s)}
          >
            <span className={`dot c-${s.cli}`} />
            <span className="thread-name">{s.title || s.native_id}</span>
            <span className="thread-time">[{s.workspace_id ?? "Tự do"}]</span>
            <span className="thread-time num">{relTime(s.modified_at)}</span>
          </button>
        ))}
      </div>
      <div className={error ? "auth-msg err" : "auth-msg"} role="alert" style={{ marginTop: 10, marginBottom: 0 }}>
        {error ? vi.errors.generic : ""}
      </div>
    </Modal>
  );
}
