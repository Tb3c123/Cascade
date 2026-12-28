import type { LocalProject } from "../api/roomProjects";
import type { RoomSnapshot, RoomWsEvent } from "../api/rooms";
import type { WorkspaceInfo } from "../api/types";
import { GitTargetForm } from "./GitTargetForm";
import { MemberList } from "./MemberList";
import { ProjectList } from "./ProjectList";
import type { RoomEntry } from "./TeamsView";

interface Props {
  room: RoomEntry; snap: RoomSnapshot; localProjects: LocalProject[]; workspaces: WorkspaceInfo[];
  apply: (ev: RoomWsEvent) => void; onLocalChange: () => void;
}

/** Tab "Máy & Git": máy đang nối kèm mã mời, Project trong phòng, rồi Git Target mặc định. */
export function RoomNodesPane({ room, snap, localProjects, workspaces, apply, onLocalChange }: Props) {
  const { git_repo_url, git_base_branch, git_push_mode } = snap.room;
  const projects = snap.projects ?? [];
  // Đổi cấu hình từ nơi khác thì dựng lại form theo giá trị mới.
  const git = <GitTargetForm key={`${git_repo_url}|${git_base_branch}|${git_push_mode}`} target={room} room={snap.room} readOnly={!!room.joinedId} apply={apply} />;
  return (
    <div className="tm-scroll">
      <MemberList room={room} snap={snap} apply={apply} />
      <ProjectList room={room} projects={projects} localProjects={localProjects} workspaces={workspaces} apply={apply} onLocalChange={onLocalChange} />
      {projects.length === 0 ? git : (
        <details className="tm-gitfold">
          <summary><b>Git mặc định</b> · dùng cho ping trong Chat và việc không gắn Project <code>({git_base_branch || "main"} · {git_push_mode || "branch"})</code></summary>
          {git}
        </details>
      )}
    </div>
  );
}
