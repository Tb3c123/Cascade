import type { IssueInput, IssuePriority, IssueStatus, TeamIssue } from "../../api/roomIssues";
import type { RoomSnapshot } from "../../api/rooms";
import { PRIORITIES, STATUSES, assigneeKey } from "./issueModel";

/** Thanh thuộc tính của Issue: trạng thái, ưu tiên, người phụ trách, nhánh Git. */
export function IssueProps({ issue, snap, busy, save }: { issue: TeamIssue; snap: RoomSnapshot; busy: boolean; save: (req: IssueInput) => void }) {
  const agents = snap.agents ?? [];
  const assign = (value: string) => {
    const [kind, ref] = [value.slice(0, 1), value.slice(2)];
    const agent = kind === "a" ? agents.find((a) => a.id === ref) : undefined;
    const member = kind === "m" ? snap.members.find((m) => m.id === ref) : undefined;
    save({ assignee_agent_id: agent?.id ?? "", assignee_member_id: member?.id ?? "", assignee_label: agent?.name ?? member?.display_name ?? "" });
  };
  return (
    <div className="tm-props">
      <label>Trạng thái
        <select value={issue.status} disabled={busy} onChange={(e) => save({ status: e.target.value as IssueStatus })}>
          {STATUSES.map(([k, l]) => <option key={k} value={k}>{l}</option>)}
        </select>
      </label>
      <label>Ưu tiên
        <select value={issue.priority} disabled={busy} onChange={(e) => save({ priority: e.target.value as IssuePriority })}>
          {PRIORITIES.map(([k, l]) => <option key={k} value={k}>{l}</option>)}
        </select>
      </label>
      <label>Phụ trách
        <select value={assigneeKey(issue)} disabled={busy} onChange={(e) => assign(e.target.value)}>
          <option value="">{(!assigneeKey(issue) && issue.assignee_label) || "Chưa giao"}</option>
          {agents.map((a) => <option key={a.id} value={`a:${a.id}`}>{a.name} (Agent)</option>)}
          {snap.members.map((m) => <option key={m.id} value={`m:${m.id}`}>{m.display_name}</option>)}
        </select>
      </label>
      <label>Nhánh Git
        <input key={issue.branch} defaultValue={issue.branch} maxLength={200} placeholder="Chưa có" disabled={busy}
          onBlur={(e) => { const v = e.target.value.trim(); if (v !== issue.branch) save({ branch: v }); }} />
      </label>
    </div>
  );
}
