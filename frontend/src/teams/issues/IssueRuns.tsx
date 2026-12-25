import { type TeamIssue, roomApi } from "../../api/roomIssues";
import type { RoomSnapshot, RoomWsEvent } from "../../api/rooms";
import { vnClock } from "../roomEvents";
import type { RoomEntry } from "../TeamsView";
import { useAction } from "../useAction";
import { RUN_LABEL, latestProgress, runsOf } from "./issueModel";

interface Props { room: RoomEntry; snap: RoomSnapshot; issue: TeamIssue; apply: (ev: RoomWsEvent) => void; onOpenThread: (id: string) => void }

export function IssueRuns({ room, snap, issue, apply, onOpenThread }: Props) {
  const runs = runsOf(snap.runs ?? [], issue.id);
  const { busy, error, run } = useAction();
  // Dừng lượt và mở Thread chỉ dành cho Host: phiên đó nằm trên máy Host.
  const host = !room.joinedId;
  // `requested_by` là mã thành viên, hoặc sẵn là tên máy khi Self-claim.
  const machine = (by: string) => snap.members.find((m) => m.id === by)?.display_name ?? (by || "Máy Cascade");

  return (
    <section className="tm-block" aria-label="Phiên chạy">
      <h3 className="tm-grp">Phiên chạy (Runs)</h3>
      {error && <p role="alert" className="tm-error">{error}</p>}
      {runs.length === 0 && <p className="tm-muted">Chưa có lượt chạy nào.</p>}
      <ul className="tm-cards">
        {runs.map((r) => {
          const note = r.status === "running" ? latestProgress(r.progress_json) : r.error || r.summary;
          return (
            <li key={r.id} className={`tm-card run-${r.status}`}>
              <div className="tm-meta">
                <b>{machine(r.requested_by)}</b>
                <span className="tm-chip">{RUN_LABEL[r.status]}</span>
                <time>{vnClock(r.created_at)}</time>
                {r.branch && <code className="tm-chip">⎇ {r.branch}</code>}
              </div>
              {note && <p className="tm-note">{note}</p>}
              <div className="tm-meta">
                {host && (r.status === "running" || r.status === "queued") && (
                  <button type="button" className="btn tm-outline" disabled={busy}
                    onClick={() => void run(async () => apply({ type: "run_updated", run: await roomApi.cancelRun(room, r.id) }))}>{r.status === "queued" ? "Hủy" : "Dừng"}</button>
                )}
                {/* Thread chỉ tồn tại trên máy Host. */}
                {host && r.thread_id && <button type="button" className="btn tm-outline" onClick={() => onOpenThread(r.thread_id)}>Mở phiên chạy</button>}
              </div>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
