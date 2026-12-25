import type { IssueInput, IssuePriority, IssueStatus, TeamIssue } from "../../api/roomIssues";
import type { RoomSnapshot } from "../../api/rooms";
import { memberLabel } from "../pingModel";
import { PRIORITIES, STATUSES } from "./issueModel";

/** Thanh thuộc tính của Issue: trạng thái, ưu tiên, máy phụ trách, nhánh Git. */
export function IssueProps({ issue, snap, busy, save }: { issue: TeamIssue; snap: RoomSnapshot; busy: boolean; save: (req: IssueInput) => void }) {
  const assign = (id: string) => {
    const member = snap.members.find((m) => m.id === id);
    save({ assignee_agent_id: "", assignee_member_id: member?.id ?? "", assignee_label: member?.display_name ?? "" });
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
      <label>Máy phụ trách
        <select value={issue.assignee_member_id} disabled={busy} onChange={(e) => assign(e.target.value)}>
          <option value="">{(!issue.assignee_member_id && issue.assignee_label) || "Chưa giao"}</option>
          {snap.members.map((m) => <option key={m.id} value={m.id}>{memberLabel(m)}</option>)}
        </select>
      </label>
      <label>Nhánh Git
        <input key={issue.branch} defaultValue={issue.branch} maxLength={200} placeholder="Chưa có" disabled={busy}
          onBlur={(e) => { const v = e.target.value.trim(); if (v !== issue.branch) save({ branch: v }); }} />
      </label>
    </div>
  );
}
