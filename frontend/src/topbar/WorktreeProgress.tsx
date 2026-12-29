import { vi } from "../shared/vi";
import { useWorktreeState } from "./useWorktreeState";
import { type WorktreeAgent, WorktreeChip } from "./WorktreeChip";
import type { WorktreeHooks } from "./worktreeHooks";
import { worktreeProgressStep, worktreeStepStatus } from "./worktreeModel";
import "./worktree-progress.css";

interface Props { threadId: string; branch?: string | null; agent?: WorktreeAgent; hooks?: WorktreeHooks }

/** Chỗ của worktree trên thanh ngữ cảnh: tiến độ khi đang chuẩn bị, lỗi khi thất bại, xong mới hiện nút Gộp. */
export function WorktreeProgress({ threadId, branch, agent, hooks }: Props) {
  const { state, status, retry, retrying, retryError } = useWorktreeState(threadId, hooks?.state, hooks?.onReady);
  if (state === "ready") {
    const name = branch || status?.branch;
    return name ? <WorktreeChip threadId={threadId} branch={name} agent={agent} /> : null;
  }
  const current = worktreeProgressStep(state, status?.step);
  if (state === "failed") {
    const reason = retryError || status?.error;
    return (
      <div className="wt-progress failed" role="alert">
        <span className="wt-err-text">{vi.worktree.failed}{reason ? ` ${reason}` : ""}</span>
        <button type="button" className="ctl wt-retry" disabled={retrying} aria-busy={retrying} onClick={() => void retry()}>
          {retrying ? vi.worktree.retrying : vi.worktree.retry}
        </button>
        {hooks && (
          <button type="button" className="ctl" onClick={() => { if (window.confirm(vi.worktree.removeConfirm)) hooks.onDelete(); }}>
            {vi.worktree.remove}
          </button>
        )}
      </div>
    );
  }
  return (
    <div className="wt-progress" role="status" aria-label={vi.worktree.preparing}>
      <ol className="wt-steps">
        {vi.worktree.steps.map((label, i) => {
          const tone = worktreeStepStatus(i, current, state);
          return <li key={label} className={tone} aria-current={tone === "active" ? "step" : undefined}>{i + 1}. {label}</li>;
        })}
      </ol>
      <progress className="wt-bar" max={3} value={current + 1} aria-label={vi.worktree.preparing} />
      {status?.has_pending && <span className="wt-pending">{vi.worktree.pending}</span>}
    </div>
  );
}
