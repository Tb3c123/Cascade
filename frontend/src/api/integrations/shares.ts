import { apiFetch } from "../client";

export interface ShareItem {
  id: string;
  title: string;
  source_path: string;
  expires_at: number;
  created_at: number;
}

export async function createShare(title: string, sourcePath: string, html: string): Promise<{ item: ShareItem; url: string }> {
  return apiFetch("/api/shares", {
    method: "POST",
    body: JSON.stringify({ title, source_path: sourcePath, html }),
  });
}

export async function listShares(sourcePath: string): Promise<ShareItem[]> {
  const q = new URLSearchParams({ source_path: sourcePath });
  const data = await apiFetch<{ items: ShareItem[] }>(`/api/shares?${q.toString()}`);
  return data.items ?? [];
}

export async function revokeShare(id: string): Promise<void> {
  await apiFetch(`/api/shares/${encodeURIComponent(id)}`, { method: "DELETE" });
}
