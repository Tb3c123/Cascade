import { apiFetch } from "../../api/client";

export type DiffScope = "turn" | "uncommitted" | "last";

export interface DiffResp {
  scope: DiffScope;
  base: string | null;
  diff: string;
  truncated: boolean;
  skipped: string[];
  skipped_count: number;
}

export function getDiff(scope: DiffScope, workspaceId?: string | null, threadId?: string | null): Promise<DiffResp> {
  const q = new URLSearchParams({ scope });
  if (workspaceId) q.set("workspace_id", workspaceId);
  if (threadId) q.set("thread_id", threadId);
  return apiFetch<DiffResp>(`/api/git/diff?${q.toString()}`);
}
