import { apiFetch } from "../api/client";

export interface Change { status: string; path: string }

export interface KitStatus {
  kit_dir: string; repo_dir: string; kit_prefix: string; remote: string; branch: string; head: string;
  upstream: string | null; ahead: number; behind: number; incoming_commits: string[];
  incoming_files: Change[]; local_changes: Change[]; fetch_error: string | null;
}

export const getKitStatus = (fetch: boolean) =>
  apiFetch<{ status: KitStatus; update_blocker: string | null }>(`/api/kit/status?fetch=${fetch}`);

export const updateKit = () =>
  apiFetch<{ updated: boolean; from: string; to: string; files: number }>("/api/kit/update", { method: "POST" });

export const commitKit = (message: string) =>
  apiFetch<{ commit: string; files: number; pushed: boolean; push_error: string | null }>("/api/kit/commit", {
    method: "POST", body: JSON.stringify({ message, push: true }),
  });

/** Tệp có thuộc kit không (đường dẫn tính từ gốc repo). */
export const inKit = (prefix: string, path: string) => !prefix || path.startsWith(`${prefix}/`);
