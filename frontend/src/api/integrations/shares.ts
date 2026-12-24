import { apiFetch } from "../client";

export interface ShareItem {
  id: string;
  title: string;
  source_path: string;
  expires_at: number;
  created_at: number;
  url?: string | null;
}

export async function createShare(title: string, sourcePath: string, html?: string, workspaceId?: string | null): Promise<{ item: ShareItem; url: string }> {
  return apiFetch("/api/shares", {
    method: "POST",
    body: JSON.stringify({ title, source_path: sourcePath, ...(html !== undefined ? { html } : {}), ...(workspaceId ? { workspace_id: workspaceId } : {}) }),
  });
}

/** Bỏ trống `sourcePath` để lấy toàn bộ link đang hoạt động. */
export async function listShares(sourcePath?: string): Promise<ShareItem[]> {
  const q = sourcePath ? `?${new URLSearchParams({ source_path: sourcePath }).toString()}` : "";
  const data = await apiFetch<{ items: ShareItem[] }>(`/api/shares${q}`);
  return data.items ?? [];
}

export async function revokeShare(id: string): Promise<void> {
  await apiFetch(`/api/shares/${encodeURIComponent(id)}`, { method: "DELETE" });
}

export async function revokeAllShares(): Promise<{ ok: boolean; revoked: number }> {
  return apiFetch("/api/shares", { method: "DELETE" });
}

/** Số giờ còn lại (làm tròn lên, tối thiểu 1) từ mốc hết hạn tính bằng giây. */
export const hoursLeft = (expiresAt: number): number => Math.max(1, Math.ceil((expiresAt * 1000 - Date.now()) / 3600000));
