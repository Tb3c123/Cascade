import { apiFetch, jsonBody } from "../../api/client";

export type CrewCli = "agy" | "claude" | "codex";
export type CrewStatus = "proposed" | "active" | "done" | "cancelled";
export type CrewMemberState = "working" | "standby" | "done" | "error";
export type CrewKind = "assign" | "handoff" | "bugfix" | "escalate" | "thinking" | "done";

export interface CrewSession {
  id: string;
  thread_id: string;
  title: string;
  mode: string;
  status: CrewStatus;
  reason: string;
  est_rounds: number;
  created_at: number;
  updated_at: number;
}

export interface CrewCliQuota {
  cli: CrewCli;
  h5_used_pct: number | null;
  week_used_pct: number | null;
  h5_reset_at: string | null;
  week_reset_at: string | null;
  stale: boolean;
  cooldown_until: number | null;
  plan_type: string | null;
  over_threshold: boolean;
}

export interface CrewMember {
  id: string;
  session_id: string;
  name: string;
  role: string;
  cli: CrewCli;
  state: CrewMemberState;
  worktree_branch: string | null;
  thinking_summary: string;
  updated_at: number;
}

export interface CrewMessage {
  id: string;
  session_id: string;
  seq: number;
  from_name: string;
  to_name: string;
  kind: CrewKind;
  round_no: number;
  content: string;
  created_at: number;
}

export interface CrewCliUsage {
  cli: CrewCli;
  runs: number;
  tokens: number;
  cost_usd: number;
}

export interface CrewUsage {
  runs: number;
  input_tokens: number;
  output_tokens: number;
  cost_usd: number;
  by_cli: CrewCliUsage[];
}

export interface CrewSnapshot {
  session: CrewSession;
  members: CrewMember[];
  messages: CrewMessage[];
  usage?: CrewUsage;
  cli_quotas?: CrewCliQuota[];
}

export type CrewAction = "approve" | "cancel" | "done";

const base = (threadId: string) => `/api/threads/${encodeURIComponent(threadId)}/crew`;

export function getCrew(threadId: string): Promise<CrewSnapshot | null> {
  return apiFetch<CrewSnapshot | null>(base(threadId));
}

export function approveCrew(threadId: string, sessionId: string, action: CrewAction): Promise<CrewSnapshot> {
  return apiFetch<CrewSnapshot>(`${base(threadId)}/approve`, {
    method: "POST",
    body: jsonBody({ session_id: sessionId, action }),
  });
}

export interface CrewMergeResult {
  ok: boolean;
  merged: boolean;
  message: string;
  conflicts?: string[];
}

export function mergeCrew(threadId: string, branch?: string): Promise<CrewMergeResult> {
  return apiFetch<CrewMergeResult>(`${base(threadId)}/merge`, { method: "POST", body: jsonBody(branch ? { branch } : {}) });
}
