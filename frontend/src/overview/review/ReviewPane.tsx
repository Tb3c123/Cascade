import { useEffect, useMemo, useState } from "react";
import { type DiffResp, type DiffScope, getDiff } from "./diffApi";
import { buildNotesPrompt } from "./notePrompt";
import { DiffFileView } from "./DiffFileView";
import { ReviewMerge } from "./ReviewMerge";
import { parseDiff } from "./diffParse";
import { reviewVi as t } from "./text";
import { useReviewNotes } from "./useReviewNotes";
import "./review.css";

export interface ReviewPaneProps {
  workspaceId?: string | null;
  threadId?: string | null;
  running: boolean;
  onInsertPrompt: (text: string) => void;
}

const SCOPES: DiffScope[] = ["turn", "uncommitted", "branch", "last"];

export function ReviewPane({ workspaceId, threadId, running, onInsertPrompt }: ReviewPaneProps) {
  const [scope, setScope] = useState<DiffScope>(threadId ? "turn" : "uncommitted");
  const [resp, setResp] = useState<DiffResp | null>(null);
  const [error, setError] = useState(false);
  const [merged, setMerged] = useState(0);
  const notes = useReviewNotes(threadId ? `t:${threadId}` : `w:${workspaceId ?? ""}`);
  const want = threadId ? scope : scope === "turn" ? "uncommitted" : scope;

  // Lượt bắt đầu, kết thúc hoặc gộp nhánh làm đổi tệp: đọc lại diff.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `running` và `merged` chỉ dùng để kích hoạt đọc lại.
  useEffect(() => {
    let alive = true;
    setError(false);
    getDiff(want, workspaceId, threadId)
      .then((r) => alive && setResp(r))
      .catch(() => alive && setError(true));
    return () => { alive = false; };
  }, [want, workspaceId, threadId, running, merged]);

  const files = useMemo(() => parseDiff(resp?.diff ?? ""), [resp]);
  const totals = files.reduce((a, f) => ({ add: a.add + f.add, del: a.del + f.del }), { add: 0, del: 0 });
  const send = () => {
    onInsertPrompt(buildNotesPrompt(notes.pending, resp?.scope ?? want));
    notes.markSent(notes.pending.map((n) => n.id));
  };

  return (
    <div className="rp-scroll rv-pane">
      <div className="rv-bar">
        <div className="seg" role="radiogroup" aria-label={t.scopeLabel}>
          {SCOPES.filter((s) => s !== "branch" || resp?.has_branch || want === "branch").map((s) => (
            <button key={s} type="button" role="radio" aria-checked={want === s} disabled={s === "turn" && !threadId}
              onClick={() => setScope(s)}>{t.scopes[s]}</button>
          ))}
        </div>
        <span className="rv-sum">
          {t.files(files.length)} <span className="ov-stat-add">+{totals.add}</span> <span className="ov-stat-del">-{totals.del}</span>
        </span>
        <span className="rv-spacer" />
        {threadId && resp?.has_branch && (
          <ReviewMerge key={threadId} threadId={threadId} branch={resp.branch ?? ""} running={running}
            onMerged={() => setMerged((n) => n + 1)} onInsertPrompt={onInsertPrompt} />
        )}
        {notes.notes.some((n) => n.resolved) && (
          <button type="button" className="btn sm ghost" onClick={notes.clearResolved}>{t.clearDone}</button>
        )}
        <button type="button" className="btn sm primary" title={t.sendTitle} disabled={!notes.pending.length} onClick={send}>
          {t.send(notes.pending.length)}
        </button>
      </div>
      {want === "turn" && resp?.scope === "uncommitted" && <p className="ov-empty">{t.noTurnBase}</p>}
      {resp?.truncated && <p className="ov-empty">{t.truncated}</p>}
      {!!resp?.skipped_count && <p className="ov-empty" title={resp.skipped.join("\n")}>{t.skipped(resp.skipped_count)}</p>}
      {error && <p className="ov-empty">{t.failed}</p>}
      {!error && !resp && <p className="ov-empty">{t.loading}</p>}
      {resp && !files.length && <p className="ov-empty">{t.empty}</p>}
      {files.map((f) => (
        <DiffFileView key={`${resp?.scope}:${f.path}`} file={f} notes={notes.notes.filter((n) => n.path === f.path)}
          onAdd={notes.add} onUpdate={notes.update} onRemove={notes.remove} />
      ))}
    </div>
  );
}
