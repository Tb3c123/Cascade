import { apiFetch, jsonBody } from "./client";
import type { ThreadRow } from "./types";

/** Cất kho (`archived: true`) hoặc mở lại một hội thoại. */
export function setThreadArchived(id: string, archived: boolean) {
  return apiFetch<{ id: string; archived_at: number | null }>(`/api/threads/${encodeURIComponent(id)}/archive`, {
    method: "PUT",
    body: jsonBody({ archived }),
  });
}

export function listArchivedThreads(cursor?: number | null) {
  const query = new URLSearchParams({ scope: "archived", limit: "100" });
  if (cursor) query.set("cursor", String(cursor));
  return apiFetch<{ items: ThreadRow[]; next_cursor: number | null }>(`/api/threads?${query}`);
}
