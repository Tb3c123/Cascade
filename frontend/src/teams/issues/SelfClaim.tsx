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
  room: RoomEntry; issue: TeamIssue; git: GitTargetInput; active: boolean; workspaces: WorkspaceInfo[]; workspaceId?: string | null;
  apply: (ev: RoomWsEvent) => void; onOpenThread: (id: string) => void;
}

/** Máy đang mở tự nhận Issue còn mở và chạy bằng CLI cục bộ. */
export function SelfClaim({ room, issue, git, active, workspaces, workspaceId, apply, onOpenThread }: Props) {
  const [threadId, setThreadId] = useState("");
  const { busy, error, run } = useAction();
  const claim = (choice: RunChoice) => void run(async () => {
    const seen = { title: issue.title, body: issue.description, git };
    const res = await (room.joinedId ? peerSelfClaim(room.joinedId, issue.id, choice, seen) : hostSelfClaim(room.roomId, issue.id, choice));
    apply({ type: "issue_upserted", issue: res.issue });
    apply({ type: "run_updated", run: res.run });
    setThreadId(res.thread_id ?? res.run.thread_id);
  });
  const open = claimable(issue.status) && !active && !threadId;
  if (!open && !threadId) return null;
  return (
    <section className="tm-block tm-claim" aria-label="Nhận việc trên máy này">
      {open && <>
        <h3 className="tm-grp">Chưa máy nào đang làm · máy nhận tự chọn CLI</h3>
        <RunPicker workspaces={workspaces} workspaceId={workspaceId} required={!!room.joinedId} busy={busy} label="Máy này nhận làm (Self-claim)" onRun={claim} />
      </>}
      {error && <p role="alert" className="tm-error">{error}</p>}
      {threadId && <button type="button" className="btn tm-outline" onClick={() => onOpenThread(threadId)}>Mở phiên chạy</button>}
    </section>
  );
}
