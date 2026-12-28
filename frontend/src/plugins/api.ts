import { apiFetch } from "../api/client";
import type { McpProbe } from "../mcp/api";
import { normalizePlugin, type RawPlugin } from "./model";

export interface PluginSkill { name: string; slug: string; dir: string; description: string; digest: string }
export interface PluginMcpDef {
  name: string; kind: string; command: string; args: string[]; url: string;
  env_keys: string[]; header_keys: string[]; source: string; digest: string;
}
export interface PluginManifest {
  name: string; description: string; skills: PluginSkill[]; mcp: PluginMcpDef[];
  ignored: string[]; partial: boolean; symlinks_skipped: number;
}
export interface PluginMcpState {
  id: string; enabled: boolean; clis: string[]; approved_hash: string | null; current_hash: string | null; needs_reapprove: boolean;
  required_inputs: string[]; set_inputs: string[]; unpinned_npx: boolean; supported: boolean; reason?: string | null;
}
export interface PluginItem {
  id: string; url: string; sha: string; enabled: boolean; clis: string[];
  manifest: PluginManifest; mcp_states?: Record<string, PluginMcpState>;
}
/** Backend trả `suggestion`; hợp đồng ghi `suggested` — nhận cả hai. */
export interface PluginConflict { name: string; slug: string; suggested?: string; suggestion?: string; reason: string }
export interface PluginPreview extends PluginManifest {
  staging_id: string; plugin_id: string; url: string; sha: string; conflicts: PluginConflict[];
}
export interface PluginDiff { skills_added: string[]; skills_removed: string[]; skills_changed: string[]; mcp_changed: string[] }
export interface PluginUpdatePreview extends PluginManifest {
  staging_id: string; old_sha: string; new_sha: string; changed: boolean; diff: PluginDiff;
}
export interface PluginMcpBody { enabled: boolean; clis: string[]; approve_hash: string; inputs?: Record<string, string> }

const at = encodeURIComponent;
const path = (id: string) => `/api/plugins/${at(id)}`;
const mcpPath = (id: string, server: string) => `${path(id)}/mcp/${at(server)}`;
const send = <T>(url: string, method: string, body?: unknown) =>
  apiFetch<T>(url, { method, body: body === undefined ? undefined : JSON.stringify(body) });
const list = async (url: string, method = "GET", body?: unknown) =>
  (await send<{ plugins: RawPlugin[] }>(url, method, body)).plugins.map(normalizePlugin);

export const getPlugins = () => list("/api/plugins");
export const previewPlugin = (url: string) => send<PluginPreview>("/api/plugins/preview", "POST", { url });
export const installPlugin = (staging_id: string, clis: string[], slugs: Record<string, string>) =>
  list("/api/plugins/install", "POST", { staging_id, clis, slugs });
export const previewPluginUpdate = (id: string) => send<PluginUpdatePreview>(`${path(id)}/update/preview`, "POST");
export const applyPluginUpdate = (id: string, staging_id: string) => list(`${path(id)}/update`, "POST", { staging_id });
export const patchPlugin = (id: string, body: { enabled?: boolean; clis?: string[] }) => list(path(id), "PATCH", body);
export const deletePlugin = (id: string) => list(path(id), "DELETE");
export const getPluginSkill = (id: string, name: string) => send<{ content: string }>(`${path(id)}/skills/${at(name)}`, "GET");
export const setPluginMcp = (id: string, server: string, body: PluginMcpBody) => list(mcpPath(id, server), "POST", body);
export const testPluginMcp = (id: string, server: string) => send<McpProbe>(`${mcpPath(id, server)}/test`, "POST");
