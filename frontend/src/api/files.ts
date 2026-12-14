import { apiFetch } from "./client";
import type { FileReadResp } from "./types";

export function readWorkspaceFile(path: string, workspaceId?: string | null): Promise<FileReadResp> {
  const q = new URLSearchParams({ path });
  if (workspaceId) q.set("workspace_id", workspaceId);
  return apiFetch<FileReadResp>(`/api/files/read?${q.toString()}`);
}

export function rawWorkspaceFileUrl(path: string, workspaceId?: string | null): string {
  const q = new URLSearchParams({ path });
  if (workspaceId) q.set("workspace_id", workspaceId);
  return `/api/files/raw?${q.toString()}`;
}
