import { apiFetch } from "../api/client";

export interface Change { status: string; path: string }

export interface KitStatus {
  kit_dir: string; repo_dir: string; kit_prefix: string; remote: string; branch: string; head: string;
  upstream: string | null; ahead: number; behind: number; incoming_commits: string[];
  incoming_files: Change[]; local_changes: Change[]; fetch_error: string | null;
}

export const getKitStatus = (fetch: boolean) =>
  apiFetch<{ status: KitStatus; update_blocker: string | null }>(`/api/kit/status?fetch=${fetch}`);

export interface ProjectDrift { name: string; dir: string; changed: string[] }
export interface ProjectsReport { available: boolean; projects: ProjectDrift[] }

export const updateKit = () =>
  apiFetch<{ updated: boolean; from: string; to: string; files: number; sync?: ProjectsReport; sync_error?: string }>(
    "/api/kit/update", { method: "POST" });

export const getKitProjects = () => apiFetch<ProjectsReport>("/api/kit/projects");
export const syncKitProjects = () => apiFetch<ProjectsReport>("/api/kit/projects/sync", { method: "POST" });

/** Số dự án vừa được ghi lại (bản trả về là trạng thái trước khi ghi). */
export const touched = (r: ProjectsReport) => r.projects.filter((p) => p.changed.length > 0).length;

export const commitKit = (message: string, push: boolean) =>
  apiFetch<{ commit: string; files: number; pushed: boolean; push_error: string | null }>("/api/kit/commit", {
    method: "POST", body: JSON.stringify({ message, push }),
  });

/** Tệp có thuộc kit không (đường dẫn tính từ gốc repo). */
export const inKit = (prefix: string, path: string) => !prefix || path.startsWith(`${prefix}/`);

export interface KitDoc { path: string; title: string }
export interface KitSkill { slug: string; category: string; summary: string; path: string; exists: boolean }
export interface KitAgent { id: string; name: string; group: string; duty: string }
export interface KitLibraryData {
  kit_dir: string; agents: KitAgent[]; agents_doc: string | null; skills: KitSkill[]; rules: KitDoc[];
}

export const getKitLibrary = () => apiFetch<KitLibraryData>("/api/kit/library");
