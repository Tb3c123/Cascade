import { vi } from "../../shared/vi";
import { useWorktreeMerge } from "../../topbar/useWorktreeMerge";
import { buildRebasePrompt } from "../../topbar/worktreeModel";
import { reviewVi } from "./text";

interface Props {
  threadId: string;
  branch: string;
  running: boolean;
  onMerged: () => void;
  onInsertPrompt: (text: string) => void;
}

/** Nút Gộp nhánh trên thanh Review; kết quả và tệp xung đột nằm ở hàng riêng bên dưới. */
export function ReviewMerge({ threadId, branch, running, onMerged, onInsertPrompt }: Props) {
  const { busy, note, conflict, merge, clear } = useWorktreeMerge(threadId);
  const run = async () => { if (await merge()) onMerged(); };
  const insert = () => {
    if (!conflict) return;
    const { base_ref: baseRef, files, pushed } = conflict;
    onInsertPrompt(buildRebasePrompt({ branch, baseRef, files, pushed }));
    clear();
  };
  return <>
    <button type="button" className="btn sm rv-btn" disabled={running || busy} aria-busy={busy}
      title={running ? reviewVi.mergeLocked : vi.worktree.mergeTitle(branch)} onClick={() => void run()}>
      {busy ? vi.worktree.merging : reviewVi.merge}
    </button>
    {note && (
      <div className="rv-merge" role="status">
        <span className={note.ok ? "rv-merge-ok" : "rv-merge-err"}>{note.text}</span>
        {conflict && <>
          <ul>{conflict.files.map((f) => <li key={f}><code>{f}</code></li>)}</ul>
          <button type="button" className="btn sm rv-btn" title={reviewVi.insertTitle} onClick={insert}>{conflict.pushed ? vi.worktree.askMerge : vi.worktree.askRebase}</button>
        </>}
      </div>
    )}
  </>;
}
