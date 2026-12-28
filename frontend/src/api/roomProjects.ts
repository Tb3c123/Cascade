// Teams 0.30.0: Project trong Room (Git Target riêng), map cục bộ và nhãn nhóm phòng.
import { apiFetch, jsonBody } from "./client";
import { type PushMode, type RoomTarget, peer } from "./rooms";

export interface RoomProject {
  id: string;
  room_id: string;
  name: string;
  git_repo_url: string;
  git_base_branch: string;
  git_push_mode: PushMode;
  archived_at: number | null;
  created_at: number;
}

export interface LocalProject {
  host_url: string;
  room_id: string;
  project_id: string;
  workspace_id: string;
}

export interface RoomGroup {
  host_url: string;
  room_id: string;
  group_label: string;
}

export interface ProjectInput {
  name?: string;
  archived?: boolean;
  git_repo_url?: string;
  git_base_branch?: string;
  git_push_mode?: PushMode;
}

const enc = encodeURIComponent;
const putLocal = (path: string, body: object) =>
  apiFetch<void>(path, { method: "PUT", body: jsonBody(body) });

export const createProject = (t: RoomTarget, req: ProjectInput) =>
  peer<RoomProject>(t, "/projects", "POST", req);
export const updateProject = (t: RoomTarget, pid: string, req: ProjectInput) =>
  peer<RoomProject>(t, `/projects/${enc(pid)}`, "PATCH", req);
export const deleteProject = (t: RoomTarget, pid: string) =>
  peer<void>(t, `/projects/${enc(pid)}`, "DELETE");

export const setLocalProject = (req: {
  joined_room_id?: string;
  room_id?: string;
  project_id: string;
  workspace_id: string;
}) => putLocal("/api/rooms/local/projects", req);

export const setRoomGroup = (req: {
  joined_room_id?: string;
  room_id?: string;
  group_label: string;
}) => putLocal("/api/rooms/local/group", req);

/** Tìm `workspace_id` cục bộ đã map cho một Project. */
export const mappedWorkspace = (
  localProjects: LocalProject[],
  hostUrl: string,
  roomId: string,
  projectId: string,
): string =>
  localProjects.find(
    (m) => m.host_url === hostUrl && m.room_id === roomId && m.project_id === projectId,
  )?.workspace_id ?? "";

/** Lấy nhãn nhóm cục bộ của một Room. */
export const groupLabelOf = (
  groups: RoomGroup[],
  hostUrl: string,
  roomId: string,
): string =>
  groups.find((g) => g.host_url === hostUrl && g.room_id === roomId)?.group_label ?? "";
