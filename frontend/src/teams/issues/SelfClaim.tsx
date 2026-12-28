import { useState } from "react";
import type { TeamIssue } from "../../api/roomIssues";
import { type GitTargetInput, type RunChoice, hostSelfClaim, peerSelfClaim } from "../../api/roomV2";
import type { RoomWsEvent } from "../../api/rooms";
import type { WorkspaceInfo } from "../../api/types";
import { RunPicker } from "../RunPicker";
import type { RoomEntry } from "../TeamsView";
import { claimable } from "../pingModel";
import { useAction } from "../useAction";

interface Props {
  room: RoomEntry; issue: TeamIssue; git: GitTargetInput; projectName?: string; mappedWs?: string; active: boolean; workspaces: WorkspaceInfo[]; workspaceId?: string | null;
  apply: (ev: RoomWsEvent) => void; onOpenNodes: () => void; onOpenThread: (id: string) => void;
}

/** Máy đang mở tự nhận Issue còn mở và chạy bằng CLI cục bộ. */
export function SelfClaim({ room, issue, git, projectName, mappedWs, active, workspaces, workspaceId, apply, onOpenNodes, onOpenThread }: Props) {
  const [threadId, setThreadId] = useState("");
  const { busy, error, run } = useAction();
  const needsMap = !!issue.project_id && !mappedWs;
  const claim = (choice: RunChoice) => void run(async () => {
    const seen = { title: issue.title, body: issue.description, project_id: issue.project_id ?? "", git };
    const res = await (room.joinedId ? peerSelfClaim(room.joinedId, issue.id, choice, seen) : hostSelfClaim(room.roomId, issue.id, choice, seen));
    apply({ type: "issue_upserted", issue: res.issue });
    apply({ type: "run_updated", run: res.run });
    setThreadId(res.thread_id ?? res.run.thread_id);
  });
  const open = claimable(issue.status) && !active && !threadId;
  if (!open && !threadId) return null;
  return (
    <section className="tm-block tm-claim" aria-label="Nhận việc trên máy này">
      {open && needsMap && (
        <div className="tm-row">
          <p className="tm-muted">Project <strong>{projectName || issue.project_id}</strong> chưa gắn thư mục cục bộ trên máy này.</p>
          <button type="button" className="btn tm-outline" onClick={onOpenNodes}>Gắn thư mục</button>
        </div>
      )}
      {open && !needsMap && <>
        <h3 className="tm-grp">Chưa máy nào đang làm · máy nhận tự chọn CLI</h3>
        <RunPicker workspaces={workspaces} workspaceId={workspaceId} required={!!room.joinedId} busy={busy} label="Máy này nhận làm (Self-claim)" onRun={claim} />
      </>}
      {error && <p role="alert" className="tm-error">{error}</p>}
      {threadId && <button type="button" className="btn tm-outline" onClick={() => onOpenThread(threadId)}>Mở phiên chạy</button>}
    </section>
  );
}
