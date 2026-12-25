import { useState } from "react";
import { type TeamIssue, roomApi } from "../../api/roomIssues";
import type { RoomSnapshot, RoomWsEvent } from "../../api/rooms";
import { vnClock } from "../roomEvents";
import type { RoomEntry } from "../TeamsView";
import { useAction } from "../useAction";
import { RUN_LABEL, latestProgress, runsOf } from "./issueModel";

interface Props { room: RoomEntry; snap: RoomSnapshot; issue: TeamIssue; apply: (ev: RoomWsEvent) => void; onOpenThread: (id: string) => void }

export function IssueRuns({ room, snap, issue, apply, onOpenThread }: Props) {
  const agents = (snap.agents ?? []).filter((a) => a.enabled);
  const [picked, setPicked] = useState("");
  const agentId = [picked, issue.assignee_agent_id].find((id) => agents.some((a) => a.id === id)) ?? agents[0]?.id;
  const runs = runsOf(snap.runs ?? [], issue.id);
  const active = runs.some((r) => r.status === "queued" || r.status === "running");
  const { busy, error, run } = useAction();
  // Chạy và dừng lượt chỉ dành cho Host: CLI và quota là của máy đó.
  const host = !room.joinedId;
  const hostMemberId = snap.members.find((m) => m.role === "host")?.id;

  return (
    <section className="tm-block" aria-label="Phiên chạy Agent">
      <h3 className="tm-grp">Phiên chạy Agent (Runs)</h3>
      {!host && <p className="tm-muted">Chỉ Host giao hoặc dừng được lượt chạy.</p>}
      {host && (
        <div className="tm-row">
          <select aria-label="Chọn Agent" value={agentId ?? ""} onChange={(e) => setPicked(e.target.value)}>
            {agents.length === 0 && <option value="">Chưa có Agent nào</option>}
            {agents.map((a) => <option key={a.id} value={a.id}>{a.name} · {a.cli_label} {a.owner_member_id === hostMemberId ? "(Máy này)" : "(Máy Peer)"}</option>)}
          </select>
          <button type="button" className="btn primary" disabled={busy || active || !agentId}
            onClick={() => void run(async () => apply({ type: "run_updated", run: await roomApi.startRun(room, issue.id, agentId) }))}>Giao Agent chạy</button>
        </div>
      )}
      {error && <p role="alert" className="tm-error">{error}</p>}
      {runs.length === 0 && <p className="tm-muted">Chưa có lượt chạy nào.</p>}
      <ul className="tm-cards">
        {runs.map((r) => {
          const note = r.status === "running" ? latestProgress(r.progress_json) : r.error || r.summary;
          return (
            <li key={r.id} className={`tm-card run-${r.status}`}>
              <div className="tm-meta">
                <b>{snap.agents?.find((a) => a.id === r.agent_id)?.name ?? "Agent đã xóa"}</b>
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
