import { useState } from "react";
import { ApiError, mergeThread } from "../api";
import type { ThreadRow } from "../api/types";
import { vi } from "../shared/vi";
import { buildRebasePrompt, isTeamThread, type MergeConflict, parseMergeConflict } from "./worktreeModel";

/** Phần chat hiện tại mà chip cần để nhờ agent xử lý xung đột. */
export interface WorktreeAgent {
  thread?: ThreadRow;
  running: boolean;
  plan: boolean;
  send: (content: string) => Promise<boolean>;
}

/** Thanh ngữ cảnh cuộn ngang trên điện thoại: kéo nút mới hiện vào tầm nhìn (tham chiếu cố định, chạy một lần). */
const reveal = (el: HTMLElement | null) => el?.scrollIntoView({ block: "nearest", inline: "nearest" });

/** Chip nhánh của chat làm trên worktree, kèm nút gộp vào nhánh chính và kết quả ngay bên cạnh. */
export function WorktreeChip({ threadId, branch, agent }: { threadId: string; branch: string; agent?: WorktreeAgent }) {
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<{ ok: boolean; text: string } | null>(null);
  const [conflict, setConflict] = useState<MergeConflict | null>(null);
  const [asking, setAsking] = useState(false);
  const merge = async () => {
    setBusy(true);
    setNote(null);
    setConflict(null);
    try {
      const r = await mergeThread(threadId);
      setNote({ ok: true, text: vi.worktree.merged[r.result] ?? r.result });
    } catch (e) {
      const found = e instanceof ApiError && e.status === 409 ? parseMergeConflict(e.body) : null;
      setConflict(found);
      const message = found ? found.error || vi.worktree.conflict : e instanceof ApiError && e.message;
      setNote({ ok: false, text: message || vi.errors.network });
    } finally {
      setBusy(false);
    }
  };
  const ask = async () => {
    if (!agent || !conflict) return;
    setAsking(true);
    const { base_ref: baseRef, files, pushed } = conflict;
    const sent = await agent.send(buildRebasePrompt({ branch, baseRef, files, pushed }));
    setAsking(false);
    if (sent) { setConflict(null); setNote(null); }
  };
  const lock = agent?.running ? vi.worktree.lockRunning : agent?.plan ? vi.worktree.lockPlan : "";
  return (
    <span className="wt-chip">
      <span className="ctl wt-name" title={vi.worktree.branchTitle(branch)}>⎇ {branch}</span>
      <button type="button" className="ctl" disabled={busy} aria-busy={busy} title={vi.worktree.mergeTitle(branch)} onClick={merge}>
        {busy ? vi.worktree.merging : vi.worktree.merge}
      </button>
      {conflict && agent && !isTeamThread(agent.thread) && (
        <button type="button" ref={reveal} className="ctl wt-ask" disabled={!!lock || asking} aria-busy={asking}
          title={lock || vi.worktree.askTitle(conflict.base_ref, conflict.files)} onClick={ask}>
          {conflict.pushed ? vi.worktree.askMerge : vi.worktree.askRebase}
        </button>
      )}
      {note && <span role="status" className={note.ok ? "wt-ok" : "wt-err"} title={note.text}>{note.text}</span>}
    </span>
  );
}
