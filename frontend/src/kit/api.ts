import { apiFetch } from "../api/client";

export type KitUpdateState = "ok" | "checking" | "waiting_idle" | "local_edits" | "diverged" | "offline" | "local_only" | "error";
export interface KitStatus {
  auto: boolean; state: KitUpdateState; checked_at: number | null; updated_at: number | null;
  message: string | null; conflict_files: number; sync_error: string | null;
}
export interface KitUpdateResult extends KitStatus { updated?: boolean; files?: number }

export const getKitStatus = () => apiFetch<KitStatus>("/api/kit/status");
export const setKitAuto = (enabled: boolean) => apiFetch<KitStatus>("/api/kit/auto", {
  method: "POST", body: JSON.stringify({ enabled }),
});
export const updateKit = () => apiFetch<KitUpdateResult>("/api/kit/update", { method: "POST" });

export interface ProjectDrift { name: string; dir: string; changed: string[] }
export interface ProjectsReport { available: boolean; projects: ProjectDrift[] }
export const getKitProjects = () => apiFetch<ProjectsReport>("/api/kit/projects");
export const syncKitProjects = () => apiFetch<ProjectsReport>("/api/kit/projects/sync", { method: "POST" });
export const touched = (r: ProjectsReport) => r.projects.filter((p) => p.changed.length > 0).length;

export interface KitDoc { path: string; title: string }
export interface KitSkill { slug: string; category: string; summary: string; path: string; exists: boolean; source?: "system" | "custom" | "plugin"; plugin_id?: string }
/** Skill nằm ngoài kit (tùy chỉnh hoặc plugin): đọc nội dung qua API thay vì đọc tệp. */
export interface KitRemoteSkill { slug: string; pluginId?: string }
export interface KitAgent { id: string; name: string; group: string; duty: string }
export interface KitLibraryData {
  kit_dir: string; agents: KitAgent[]; agents_doc: string | null; skills: KitSkill[]; rules: KitDoc[];
}
export const getKitLibrary = () => apiFetch<KitLibraryData>("/api/kit/library");
