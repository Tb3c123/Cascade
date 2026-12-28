import { type IssueInput, type TeamIssue, roomApi } from "../../api/roomIssues";
import type { RoomSnapshot, RoomWsEvent } from "../../api/rooms";
import type { WorkspaceInfo } from "../../api/types";
import type { RoomEntry } from "../TeamsView";
import { useAction } from "../useAction";
import { ArtifactLink } from "./ArtifactLink";
import { IssueComments } from "./IssueComments";
import { IssueProps } from "./IssueProps";
import { IssueRuns } from "./IssueRuns";
import { SelfClaim } from "./SelfClaim";
import { artifactId, runsOf } from "./issueModel";

interface Props {
  room: RoomEntry; snap: RoomSnapshot; issue: TeamIssue; live: boolean; selfId: string; workspaces: WorkspaceInfo[]; workspaceId?: string | null;
  apply: (ev: RoomWsEvent) => void; onBack: () => void; onOpenThread: (id: string) => void;
}

export function IssueDetail({ room, snap, issue, live, selfId, workspaces, workspaceId, apply, onBack, onOpenThread }: Props) {
  const { busy, error, run } = useAction();
  const save = (req: IssueInput) => void run(async () => apply({ type: "issue_upserted", issue: await roomApi.updateIssue(room, issue.id, req) }));
  const artId = artifactId(issue, snap.runs ?? []);
  const active = runsOf(snap.runs ?? [], issue.id).some((r) => r.status === "queued" || r.status === "running");
  const git = { git_repo_url: snap.room.git_repo_url ?? "", git_base_branch: snap.room.git_base_branch ?? "", git_push_mode: snap.room.git_push_mode ?? "branch" };
  return (
    <div className="tm-fill">
      <div className="tm-top tm-wrap">
        <button type="button" className="btn ghost" onClick={onBack}>← Board</button>
        <span className="tm-code-id">{issue.code}</span>
        <span className="tm-grow" />
        {issue.status === "in_review" && <button type="button" className="btn primary" disabled={busy} onClick={() => save({ status: "done" })}>Duyệt → Done</button>}
        <ArtifactLink room={room} artId={artId} reportUrl={issue.report_url} />
      </div>
      <div className="tm-scroll">
        <h2 className="tm-title">{issue.title}</h2>
        <p className="tm-desc">{issue.description || "Chưa có mô tả."}</p>
        <IssueProps issue={issue} snap={snap} busy={busy} save={save} />
        {error && <p role="alert" className="tm-error">{error}</p>}
        <SelfClaim room={room} issue={issue} git={git} active={active} workspaces={workspaces} workspaceId={workspaceId} apply={apply} onOpenThread={onOpenThread} />
        <IssueRuns room={room} snap={snap} issue={issue} apply={apply} onOpenThread={onOpenThread} />
        <IssueComments room={room} issueId={issue.id} code={issue.code} comments={snap.comments?.[issue.id] ?? []} snap={snap} selfId={selfId} live={live} workspaceId={workspaceId} apply={apply} />
      </div>
    </div>
  );
}
