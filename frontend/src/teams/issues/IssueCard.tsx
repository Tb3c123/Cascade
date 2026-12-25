import type { TeamIssue, TeamIssueRun } from "../../api/roomIssues";
import { artifactId, priorityLabel, runsOf } from "./issueModel";

export function IssueCard({ issue, runs, assignee, onOpen }: { issue: TeamIssue; runs: TeamIssueRun[]; assignee: string; onOpen: (id: string) => void }) {
  const running = runsOf(runs, issue.id).some((r) => r.status === "running");
  return (
    <button type="button" className="tm-issue" onClick={() => onOpen(issue.id)}>
      <span className="tm-code-id">{issue.code}</span>
      <span className="tm-issue-title">{issue.title}</span>
      <span className="tm-meta">
        <span className={`tm-chip tm-pri-${issue.priority}`}>{priorityLabel(issue.priority)}</span>
        {assignee && <span className="tm-chip">{assignee}</span>}
        {running && <span className="tm-running">● Đang chạy</span>}
        {(issue.report_url || artifactId(issue, runs)) && <span className="tm-chip">📄 Artifact</span>}
      </span>
    </button>
  );
}
