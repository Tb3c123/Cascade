import { useState } from "react";
import { ApiError, mergeThread } from "../api";
import { vi } from "../shared/vi";
import { type MergeConflict, parseMergeConflict } from "./worktreeModel";

/** Gộp nhánh worktree vào nhánh chính; dùng chung cho chip trên Topbar và tab Review. */
export function useWorktreeMerge(threadId: string) {
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<{ ok: boolean; text: string } | null>(null);
  const [conflict, setConflict] = useState<MergeConflict | null>(null);
  /** Trả `true` khi máy chủ đã gộp xong. */
  const merge = async () => {
    setBusy(true);
    setNote(null);
    setConflict(null);
    try {
      const r = await mergeThread(threadId);
      setNote({ ok: true, text: vi.worktree.merged[r.result] ?? r.result });
      return true;
    } catch (e) {
      const found = e instanceof ApiError && e.status === 409 ? parseMergeConflict(e.body) : null;
      setConflict(found);
      const message = found ? found.error || vi.worktree.conflict : e instanceof ApiError && e.message;
      setNote({ ok: false, text: message || vi.errors.network });
      return false;
    } finally {
      setBusy(false);
    }
  };
  const clear = () => { setConflict(null); setNote(null); };
  return { busy, note, conflict, merge, clear };
}
