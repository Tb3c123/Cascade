// Hàm thuần cho Issue Workspace: nhóm cột, lọc, hộp việc, tiến độ lượt chạy.
import type { InboxItem, IssuePriority, IssueStatus, TeamAgent, TeamIssue, TeamIssueRun } from "../../api/roomIssues";
import type { RoomMember } from "../../api/rooms";

export const STATUSES: [IssueStatus, string][] = [["backlog", "Backlog"], ["todo", "Todo"], ["in_progress", "In Progress"], ["in_review", "In Review"], ["done", "Done"]];
export const PRIORITIES: [IssuePriority, string][] = [["urgent", "Khẩn"], ["high", "Cao"], ["medium", "Vừa"], ["low", "Thấp"]];
export const RUN_LABEL: Record<TeamIssueRun["status"], string> = { queued: "Đang chờ máy sở hữu duyệt nhận", running: "Đang chạy", completed: "Hoàn tất", failed: "Lỗi", cancelled: "Đã dừng" };
export const priorityLabel = (p: IssuePriority) => PRIORITIES.find(([k]) => k === p)?.[1] ?? p;

export const groupByStatus = (issues: TeamIssue[]) =>
  STATUSES.map(([status, label]) => ({ status, label, items: issues.filter((i) => i.status === status) }));

/** Giá trị người phụ trách dùng cho `<select>`: `a:<agent>`, `m:<member>` hoặc rỗng. */
export const assigneeKey = (i: TeamIssue) => (i.assignee_agent_id ? `a:${i.assignee_agent_id}` : i.assignee_member_id ? `m:${i.assignee_member_id}` : "");

export function assigneeName(i: TeamIssue, agents: TeamAgent[], members: RoomMember[]): string {
  const agent = agents.find((a) => a.id === i.assignee_agent_id);
  const member = members.find((m) => m.id === i.assignee_member_id);
  return agent?.name ?? member?.display_name ?? i.assignee_label;
}

export const filterIssues = (issues: TeamIssue[], priority: string, assignee: string) =>
  issues.filter((i) => (!priority || i.priority === priority) && (!assignee || assigneeKey(i) === assignee));

/** Lượt của một Issue, mới nhất trước. */
export const runsOf = (runs: TeamIssueRun[], issueId: string) =>
  runs.filter((r) => r.issue_id === issueId).sort((a, b) => b.created_at - a.created_at);

/** Issue chờ duyệt, lượt đang chờ, và lượt lỗi còn là lượt mới nhất của Issue chưa xong. */
export function inboxItems(issues: TeamIssue[], runs: TeamIssueRun[]): InboxItem[] {
  const out: InboxItem[] = [];
  for (const i of issues) {
    const base = { issue_id: i.id, issue_code: i.code, issue_title: i.title };
    const mine = runsOf(runs, i.id);
    if (i.status === "in_review") out.push({ ...base, kind: "in_review", run_id: mine[0]?.id, summary: mine[0]?.summary ?? "", updated_at: i.updated_at });
    for (const [n, r] of mine.entries()) {
      const failed = r.status === "failed" && n === 0 && i.status !== "done";
      if (r.status === "queued" || failed) out.push({ ...base, kind: failed ? "run_failed" : "run_queued", run_id: r.id, summary: r.error || r.summary, updated_at: r.finished_at ?? r.created_at });
    }
  }
  return out.sort((a, b) => b.updated_at - a.updated_at);
}

/** Dòng tiến độ mới nhất; chấp nhận mảng chuỗi, mảng đối tượng hoặc một đối tượng. */
export function latestProgress(json: string): string {
  try {
    const data: unknown = JSON.parse(json);
    const last: unknown = Array.isArray(data) ? data[data.length - 1] : data;
    if (typeof last === "string") return last;
    const o = (last ?? {}) as Record<string, unknown>;
    const found = [o.text, o.message, o.label, o.summary, o.title, o.name].find((v) => typeof v === "string" && v);
    return (found as string | undefined) ?? "";
  } catch {
    return "";
  }
}

/** Mã Artifact bền: ưu tiên lượt chạy mới nhất có báo cáo, rồi tới link của Issue. */
export function artifactId(issue: TeamIssue, runs: TeamIssueRun[]): string {
  const fromRun = runsOf(runs, issue.id).find((r) => r.artifact_id)?.artifact_id;
  return fromRun ?? /\/artifacts\/([A-Za-z0-9_-]+)$/.exec(issue.report_url)?.[1] ?? "";
}
