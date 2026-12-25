// Teams Issue Workspace: kiểu dữ liệu và API Issue, Agent, Run, Artifact.
import { apiFetch } from "./client";
import { type RoomMessage, type RoomTarget, peer, peerText } from "./rooms";
import type { CliName, ExecutionMode, TierName } from "./types";

export type IssueStatus = "backlog" | "todo" | "in_progress" | "in_review" | "done";
export type IssuePriority = "urgent" | "high" | "medium" | "low";
export interface TeamIssue {
  id: string; room_id: string; seq_no: number; code: string; title: string; description: string;
  status: IssueStatus; priority: IssuePriority; assignee_member_id: string; assignee_agent_id: string;
  assignee_label: string; created_by: string; external_ref: string; branch: string; report_url: string;
  created_at: number; updated_at: number;
}
export interface AgentLocal {
  workspace_id: string; cli: CliName; tier: TierName; execution_mode: ExecutionMode;
  instructions: string; skills: string[]; auto_claim: boolean; daily_limit: number;
}
export interface TeamAgent {
  id: string; room_id: string; owner_member_id: string; name: string; role: string;
  cli_label: string; enabled: boolean; created_at: number; local?: AgentLocal;
}
export interface TeamIssueRun {
  id: string; issue_id: string; room_id: string; agent_id: string; requested_by: string;
  status: "queued" | "running" | "completed" | "failed" | "cancelled";
  progress_json: string; summary: string; branch: string; artifact_id: string; error: string;
  thread_id: string; run_id: string; created_at: number; started_at: number | null; finished_at: number | null;
}
export interface InboxItem {
  kind: "in_review" | "run_queued" | "run_failed";
  issue_id: string; issue_code: string; issue_title: string; run_id?: string; summary: string; updated_at: number;
}
export type IssueInput = Partial<Pick<TeamIssue, "title" | "description" | "status" | "priority"
  | "assignee_member_id" | "assignee_agent_id" | "assignee_label" | "branch" | "external_ref">>;
export interface AgentInput { name: string; role: string; enabled: boolean; local: AgentLocal }
export interface SkillItem { slug: string; category: string; summary: string }

const id = encodeURIComponent;

export const roomApi = {
  createIssue: (t: RoomTarget, req: IssueInput) => peer<TeamIssue>(t, "/issues", "POST", req),
  updateIssue: (t: RoomTarget, iid: string, req: IssueInput) => peer<TeamIssue>(t, `/issues/${id(iid)}`, "PATCH", req),
  /** Snapshot chỉ kèm 20 lượt chạy gần nhất; route này trả tới 200. */
  listRuns: async (t: RoomTarget) => (await peer<{ runs: TeamIssueRun[] }>(t, "/issues")).runs,
  listComments: async (t: RoomTarget, iid: string) => (await peer<{ comments: RoomMessage[] }>(t, `/issues/${id(iid)}/comments`)).comments,
  /** Host bản mới trả `{ comment, triggered_run_ids }`, bản cũ trả thẳng bình luận. */
  addComment: async (t: RoomTarget, iid: string, req: { body: string; branch?: string; report_url?: string; mention_agent_ids?: string[] }) => {
    const res = await peer<RoomMessage & { comment?: RoomMessage; triggered_run_ids?: string[] }>(t, `/issues/${id(iid)}/comments`, "POST", req);
    const { comment, triggered_run_ids, ...flat } = res;
    return { comment: comment ?? flat, triggered: triggered_run_ids };
  },
  // Máy chủ nhận cấu hình cục bộ ở dạng phẳng, không lồng trong `local`.
  createAgent: (t: RoomTarget, { local, ...req }: AgentInput) => peer<TeamAgent>(t, "/agents", "POST", { ...req, ...local }),
  updateAgent: (t: RoomTarget, aid: string, { local, ...req }: AgentInput) =>
    peer<TeamAgent>(t, `/agents/${id(aid)}`, "PATCH", { ...req, ...local }),
  deleteAgent: (t: RoomTarget, aid: string) => peer<void>(t, `/agents/${id(aid)}`, "DELETE"),
  startRun: (t: RoomTarget, iid: string, agent_id?: string) => peer<TeamIssueRun>(t, `/issues/${id(iid)}/runs`, "POST", { agent_id }),
  cancelRun: (t: RoomTarget, rid: string) => peer<TeamIssueRun>(t, `/runs/${id(rid)}/cancel`, "POST", {}),
  revokeMember: (t: RoomTarget, mid: string) => peer<void>(t, `/members/${id(mid)}`, "DELETE"),
  artifactPath: (t: RoomTarget, artId: string) => `${t.hostUrl}/api/rooms/${id(t.roomId)}/artifacts/${id(artId)}`,
  artifactHtml: (t: RoomTarget, artId: string) => peerText(t, `/artifacts/${id(artId)}`),
  listSkills: async () => (await apiFetch<{ items: SkillItem[] }>("/api/skills")).items,
};
