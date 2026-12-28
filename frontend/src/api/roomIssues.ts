// Teams Issue Workspace: kiểu dữ liệu và API Issue, Run, Artifact.
import { type RoomMessage, type RoomTarget, peer, peerText } from "./rooms";

export type IssueStatus = "backlog" | "todo" | "in_progress" | "in_review" | "done";
export type IssuePriority = "urgent" | "high" | "medium" | "low";
export interface TeamIssue {
  id: string; room_id: string; seq_no: number; code: string; title: string; description: string;
  status: IssueStatus; priority: IssuePriority; assignee_member_id: string; assignee_agent_id: string;
  assignee_label: string; created_by: string; external_ref: string; branch: string; report_url: string;
  project_id?: string; channel_id?: string; created_at: number; updated_at: number;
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
  | "assignee_member_id" | "assignee_agent_id" | "assignee_label" | "branch" | "external_ref" | "project_id" | "channel_id">>;
const id = encodeURIComponent;

export const roomApi = {
  createIssue: (t: RoomTarget, req: IssueInput) => peer<TeamIssue>(t, "/issues", "POST", req),
  updateIssue: (t: RoomTarget, iid: string, req: IssueInput) => peer<TeamIssue>(t, `/issues/${id(iid)}`, "PATCH", req),
  /** Snapshot chỉ kèm 20 lượt chạy gần nhất; route này trả tới 200. */
  listRuns: async (t: RoomTarget) => (await peer<{ runs: TeamIssueRun[] }>(t, "/issues")).runs,
  listComments: async (t: RoomTarget, iid: string) => (await peer<{ comments: RoomMessage[] }>(t, `/issues/${id(iid)}/comments`)).comments,
  /** Host bản mới trả `{ comment, … }`, bản cũ trả thẳng bình luận. */
  addComment: async (t: RoomTarget, iid: string, req: { body: string; branch?: string; report_url?: string }) => {
    const res = await peer<RoomMessage & { comment?: RoomMessage }>(t, `/issues/${id(iid)}/comments`, "POST", req);
    return res.comment ?? res;
  },
  cancelRun: (t: RoomTarget, rid: string) => peer<TeamIssueRun>(t, `/runs/${id(rid)}/cancel`, "POST", {}),
  revokeMember: (t: RoomTarget, mid: string) => peer<void>(t, `/members/${id(mid)}`, "DELETE"),
  artifactPath: (t: RoomTarget, artId: string) => `${t.hostUrl}/api/rooms/${id(t.roomId)}/artifacts/${id(artId)}`,
  artifactHtml: (t: RoomTarget, artId: string) => peerText(t, `/artifacts/${id(artId)}`),
};
