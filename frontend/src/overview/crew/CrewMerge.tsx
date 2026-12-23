import { useState } from "react";
import { type CrewMergeResult, type CrewSnapshot, mergeCrew } from "./crewApi";

/** Gộp thủ công từng nhánh; không bao giờ tự gộp. */
export function CrewMerge({ threadId, crew, running }: { threadId: string; crew: CrewSnapshot; running: boolean }) {
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<CrewMergeResult | null>(null);
  const { status } = crew.session;
  const branches = [...new Set(crew.members.flatMap((m) => (m.worktree_branch ? [m.worktree_branch] : [])))];
  // Phiên chờ duyệt chưa tạo nhánh nào.
  if (status === "proposed" || (!branches.length && status === "cancelled")) return null;

  const merge = async (branch?: string) => {
    setBusy(true);
    setResult(null);
    try {
      setResult(await mergeCrew(threadId, branch));
    } catch (e) {
      setResult({ ok: false, merged: false, message: e instanceof Error && e.message ? e.message : "Không gộp được nhánh." });
    } finally {
      setBusy(false);
    }
  };
  const button = (branch?: string) => (
    <button type="button" className="btn sm cw-outline" disabled={busy || running} aria-label={branch ? `Gộp nhánh ${branch}` : undefined} onClick={() => void merge(branch)}>Gộp nhánh</button>
  );

  return (
    <section className="cw-merge" aria-label="Gộp nhánh">
      {branches.map((b) => <div key={b} className="cw-mergerow"><span className="cw-branch">{b}</span>{button(b)}</div>)}
      {!branches.length && <div className="cw-mergerow"><span className="cw-branch">Nhánh của chat</span>{button()}</div>}
      {result && (
        <div className={result.ok ? "cw-mergeok" : "cw-error"} role={result.ok ? "status" : "alert"}>
          <div>
            {result.message}
            {result.conflicts && <ul>{result.conflicts.map((file) => <li key={file}>{file}</li>)}</ul>}
          </div>
        </div>
      )}
    </section>
  );
}
