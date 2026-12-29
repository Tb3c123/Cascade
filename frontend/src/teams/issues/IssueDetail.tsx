import { type IssueInput, type TeamIssue, roomApi } from "../../api/roomIssues";
import { type LocalProject, mappedWorkspace } from "../../api/roomProjects";
import type { RoomSnapshot, RoomWsEvent } from "../../api/rooms";
import type { WorkspaceInfo } from "../../api/types";
import type { RoomEntry } from "../TeamsView";
import { useAction } from "../useAction";
import { ArtifactLink } from "./ArtifactLink";
import { IssueComments } from "./IssueComments";
import { IssueProps } from "./IssueProps";
import { IssueRuns } from "./IssueRuns";
import { IssueThreads } from "./IssueThreads";
import { SelfClaim } from "./SelfClaim";
import { artifactId, runsOf } from "./issueModel";

interface Props {
  room: RoomEntry; snap: RoomSnapshot; issue: TeamIssue; localProjects: LocalProject[]; live: boolean; selfId: string; workspaces: WorkspaceInfo[]; workspaceId?: string | null;
  apply: (ev: RoomWsEvent) => void; onBack: () => void; onOpenNodes: () => void; onOpenThread: (id: string) => void;
}

export function IssueDetail({ room, snap, issue, localProjects, live, selfId, workspaces, workspaceId, apply, onBack, onOpenNodes, onOpenThread }: Props) {
  const { busy, error, run } = useAction();
  const save = (req: IssueInput) => void run(async () => apply({ type: "issue_upserted", issue: await roomApi.updateIssue(room, issue.id, req) }));
  const artId = artifactId(issue, snap.runs ?? []);
  const active = runsOf(snap.runs ?? [], issue.id).some((r) => r.status === "queued" || r.status === "running");
  const proj = issue.project_id ? snap.projects?.find((p) => p.id === issue.project_id) : undefined;
  const git = proj
    ? { git_repo_url: proj.git_repo_url, git_base_branch: proj.git_base_branch, git_push_mode: proj.git_push_mode }
    : { git_repo_url: snap.room.git_repo_url ?? "", git_base_branch: snap.room.git_base_branch ?? "", git_push_mode: snap.room.git_push_mode ?? "branch" };
  const mappedWs = issue.project_id ? mappedWorkspace(localProjects, room.hostUrl, room.roomId, issue.project_id) : "";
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
        <SelfClaim room={room} issue={issue} git={git} projectName={proj?.name} mappedWs={mappedWs} active={active} workspaces={workspaces} workspaceId={mappedWs || workspaceId} apply={apply} onOpenNodes={onOpenNodes} onOpenThread={onOpenThread} />
        <IssueThreads room={room} issueId={issue.id} onOpenThread={onOpenThread}
          signal={`${issue.status}|${runsOf(snap.runs ?? [], issue.id).map((r) => `${r.id}:${r.status}`).join()}`} />
        <IssueRuns room={room} snap={snap} issue={issue} apply={apply} onOpenThread={onOpenThread} />
        <IssueComments room={room} issueId={issue.id} code={issue.code} comments={snap.comments?.[issue.id] ?? []} snap={snap} selfId={selfId} live={live} workspaceId={workspaceId} apply={apply} />
      </div>
    </div>
  );
}
