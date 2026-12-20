import { useState } from "react";
import { ApiError, mergeThread } from "../api";
import { vi } from "../shared/vi";

/** Chip nhánh của chat làm trên worktree, kèm nút gộp vào nhánh chính và kết quả ngay bên cạnh. */
export function WorktreeChip({ threadId, branch }: { threadId: string; branch: string }) {
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<{ ok: boolean; text: string } | null>(null);
  const merge = async () => {
    setBusy(true);
    setNote(null);
    try {
      const r = await mergeThread(threadId);
      setNote({ ok: true, text: vi.worktree.merged[r.result] ?? r.result });
    } catch (e) {
      setNote({ ok: false, text: e instanceof ApiError && e.message ? e.message : vi.errors.network });
    } finally {
      setBusy(false);
    }
  };
  return (
    <span className="wt-chip">
      <span className="ctl wt-name" title={vi.worktree.branchTitle(branch)}>⎇ {branch}</span>
      <button type="button" className="ctl" disabled={busy} aria-busy={busy} title={vi.worktree.mergeTitle(branch)} onClick={merge}>
        {busy ? vi.worktree.merging : vi.worktree.merge}
      </button>
      {note && <span role="status" className={note.ok ? "wt-ok" : "wt-err"} title={note.text}>{note.text}</span>}
    </span>
  );
}
