import type { LocalProject } from "../api/roomProjects";
import type { RoomSnapshot, RoomWsEvent } from "../api/rooms";
import type { WorkspaceInfo } from "../api/types";
import { AiPolicyPanel } from "./ai/AiPolicyPanel";
import type { AiPolicyState } from "./ai/useAiPolicy";
import { GitTargetForm } from "./GitTargetForm";
import { MemberList } from "./MemberList";
import { ProjectList } from "./ProjectList";
import { RoomWorkspaceField } from "./RoomWorkspaceField";
import type { RoomEntry } from "./TeamsView";

interface Props {
  room: RoomEntry; snap: RoomSnapshot; localProjects: LocalProject[]; workspaces: WorkspaceInfo[];
  apply: (ev: RoomWsEvent) => void; onLocalChange: () => void; policy: AiPolicyState;
}

/** Tab "Máy & Git": máy đang nối kèm mã mời, Git mặc định của phòng, rồi các Project. */
export function RoomNodesPane({ room, snap, localProjects, workspaces, apply, onLocalChange, policy }: Props) {
  const { git_repo_url, git_base_branch, git_push_mode } = snap.room;
  return (
    <div className="tm-scroll tm-nodes">
      <MemberList room={room} snap={snap} apply={apply} />
      <AiPolicyPanel policy={policy} />
      {/* Đổi cấu hình từ nơi khác thì dựng lại form theo giá trị mới. */}
      <GitTargetForm key={`${git_repo_url}|${git_base_branch}|${git_push_mode}`} target={room} room={snap.room} readOnly={!!room.joinedId} apply={apply}>
        <RoomWorkspaceField room={room} url={git_repo_url ?? ""} branch={git_base_branch ?? ""} workspaces={workspaces} />
      </GitTargetForm>
      <ProjectList room={room} projects={snap.projects ?? []} localProjects={localProjects} workspaces={workspaces} apply={apply} onLocalChange={onLocalChange} />
    </div>
  );
}
