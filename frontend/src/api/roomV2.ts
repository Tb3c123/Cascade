// Teams v2: Git Target, trạng thái `@ping`, tự chạy tin ping và Self-claim Issue.
import { apiFetch, jsonBody } from "./client";
import type { TeamIssue, TeamIssueRun } from "./roomIssues";
import { type PushMode, type RoomMessage, type RoomTarget, type TeamRoom, peer } from "./rooms";
import type { CliPref, ExecutionMode } from "./types";

export interface GitTargetInput { git_repo_url: string; git_base_branch: string; git_push_mode: PushMode }
export interface SeenInput { title?: string; body: string; project_id?: string; git: GitTargetInput }
export type RunMode = Extract<ExecutionMode, "plan" | "edit" | "auto">;
/** Cách máy nhận chạy việc; `cli: "auto"` để Orchestrator cục bộ tự chọn theo quota. */
export interface RunChoice { workspace_id: string; cli: CliPref; execution_mode: RunMode }
export interface StartedRun { thread_id: string; run_id: string }
export interface ClaimResult { issue: TeamIssue; run: TeamIssueRun; thread_id?: string }

const id = encodeURIComponent;
const post = <T>(path: string, body: object) => apiFetch<T>(path, { method: "POST", body: jsonBody(body) });
const local = ({ workspace_id, ...rest }: RunChoice) => ({ ...rest, workspace_id: workspace_id || undefined });

export const updateGit = (t: RoomTarget, req: GitTargetInput) => peer<TeamRoom>(t, "/git", "PATCH", req);
export const setPingStatus = (t: RoomTarget, mid: string, ping_status: "acked" | "working" | "replied") =>
  peer<RoomMessage>(t, `/messages/${id(mid)}/status`, "PATCH", { ping_status });

// Các lệnh chạy luôn gọi máy này: CLI và quota là của máy đang mở giao diện.
export const runHostPing = (roomId: string, mid: string, c: RunChoice) =>
  post<StartedRun>(`/api/rooms/${id(roomId)}/messages/${id(mid)}/run`, local(c));
export const runPeerPing = (mid: string, c: RunChoice, seen?: SeenInput) =>
  post<StartedRun>(`/api/rooms/peer/pings/${id(mid)}/run`, { ...local(c), seen });
export const hostSelfClaim = (roomId: string, iid: string, c: RunChoice, seen?: SeenInput) =>
  post<ClaimResult>(`/api/rooms/${id(roomId)}/issues/${id(iid)}/self-claim`, { ...local(c), seen });
export const peerSelfClaim = (joined_room_id: string, issue_id: string, c: RunChoice, seen?: SeenInput) =>
  post<ClaimResult>("/api/rooms/peer/self-claim", { joined_room_id, issue_id, ...local(c), seen });
