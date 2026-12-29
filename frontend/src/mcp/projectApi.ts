import { apiFetch } from "../api/client";
import type { ProjectMode } from "./projectModel";

export interface ProjectMcpItem {
  id: string;
  name: string;
  source: "preset" | "custom" | "plugin" | "system";
  global_enabled: boolean;
  clis: string[];
  override: boolean | null;
  effective_claude: boolean;
  effective_codex: boolean;
  locked: boolean;
}
export interface ProjectMcpView { workspace_id: string; agy_note: string; items: ProjectMcpItem[] }

const base = (ws: string) => `/api/mcp/projects/${encodeURIComponent(ws)}`;
export const getProjectMcp = (ws: string) => apiFetch<ProjectMcpView>(base(ws));
export const setProjectMcp = (ws: string, id: string, mode: ProjectMode) =>
  apiFetch<unknown>(`${base(ws)}/${encodeURIComponent(id)}`, { method: "PUT", body: JSON.stringify({ mode }) });
