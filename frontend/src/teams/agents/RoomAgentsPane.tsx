import { useState } from "react";
import { type TeamAgent, roomApi } from "../../api/roomIssues";
import type { RoomSnapshot, RoomWsEvent } from "../../api/rooms";
import type { WorkspaceInfo } from "../../api/types";
import type { RoomEntry } from "../TeamsView";
import { useAction } from "../useAction";
import { AgentModal } from "./AgentModal";
import { MemberList } from "./MemberList";

interface Props { room: RoomEntry; snap: RoomSnapshot; workspaces: WorkspaceInfo[]; apply: (ev: RoomWsEvent) => void }

export function RoomAgentsPane({ room, snap, workspaces, apply }: Props) {
  const [editing, setEditing] = useState<TeamAgent | "new" | null>(null);
  const { busy, error, run } = useAction();
  const host = !room.joinedId;
  const agents = snap.agents ?? [];
  const remove = (a: TeamAgent) => {
    if (window.confirm(`Xóa Agent “${a.name}”?`)) void run(async () => { await roomApi.deleteAgent(room, a.id); apply({ type: "agent_removed", agent_id: a.id }); });
  };
  return (
    <div className="tm-fill">
      <div className="tm-top">
        <b>Agents &amp; Máy chạy</b>
        {host && <button type="button" className="btn primary" onClick={() => setEditing("new")}>+ Tạo Agent</button>}
      </div>
      {error && <p role="alert" className="tm-error">{error}</p>}
      <div className="tm-scroll">
        {agents.length === 0 && <p className="tm-muted">Chưa có Agent nào.</p>}
        <ul className="tm-cards">
          {agents.map((a) => {
            const busyRun = (snap.runs ?? []).find((r) => r.agent_id === a.id && r.status === "running");
            const code = snap.issues?.find((i) => i.id === busyRun?.issue_id)?.code;
            return (
              <li key={a.id} className="tm-card">
                <b>{a.name} · {a.role}</b>
                <span className="tm-muted">CLI: {a.cli_label}{a.local && ` (${a.local.tier}, ${a.local.execution_mode})`}{a.local?.skills.length ? ` · Skills: ${a.local.skills.join(", ")}` : ""}</span>
                <div className="tm-meta">
                  <span className="tm-chip">{!a.enabled ? "Tạm tắt" : busyRun ? `Đang chạy ${code ?? ""}` : "Sẵn sàng"}</span>
                  {a.local?.auto_claim && <span className="tm-chip tm-auto">Auto-claim · ≤{a.local.daily_limit}/ngày</span>}
                  {host && <button type="button" className="btn ghost" onClick={() => setEditing(a)}>Sửa</button>}
                  {host && <button type="button" className="btn ghost tm-danger" disabled={busy} onClick={() => remove(a)}>Xóa</button>}
                </div>
              </li>
            );
          })}
        </ul>
        <MemberList room={room} snap={snap} apply={apply} />
      </div>
      {editing && (
        <AgentModal room={room} agent={editing === "new" ? null : editing} workspaces={workspaces} defaultWorkspaceId={snap.room.workspace_id ?? ""}
          onClose={() => setEditing(null)}
          onSaved={(agent) => { apply({ type: "agent_upserted", agent }); setEditing(null); }} />
      )}
    </div>
  );
}
