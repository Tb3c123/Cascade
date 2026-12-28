import type { LocalProject } from "../api/roomProjects";
import type { RoomSnapshot, RoomWsEvent } from "../api/rooms";
import type { WorkspaceInfo } from "../api/types";
import { GitTargetForm } from "./GitTargetForm";
import { InviteBar } from "./InviteBar";
import { MemberList } from "./MemberList";
import { ProjectList } from "./ProjectList";
import type { RoomEntry } from "./TeamsView";

interface Props {
  room: RoomEntry; snap: RoomSnapshot; localProjects: LocalProject[]; workspaces: WorkspaceInfo[];
  apply: (ev: RoomWsEvent) => void; onLocalChange: () => void;
}

/** Mục "Máy & Git": Git Target mặc định, Project trong phòng, máy đang nối và mã mời. */
export function RoomNodesPane({ room, snap, localProjects, workspaces, apply, onLocalChange }: Props) {
  const { git_repo_url, git_base_branch, git_push_mode } = snap.room;
  return (
    <div className="tm-fill">
      <div className="tm-top">
        <b>Máy &amp; Git</b>
        {!room.joinedId && <InviteBar room={snap.room} />}
      </div>
      <div className="tm-scroll">
        {/* Đổi cấu hình từ nơi khác thì dựng lại form theo giá trị mới. */}
        <GitTargetForm key={`${git_repo_url}|${git_base_branch}|${git_push_mode}`} target={room} room={snap.room} readOnly={!!room.joinedId} apply={apply} />
        <ProjectList room={room} projects={snap.projects ?? []} localProjects={localProjects} workspaces={workspaces} apply={apply} onLocalChange={onLocalChange} />
        <MemberList room={room} snap={snap} apply={apply} />
      </div>
    </div>
  );
}
