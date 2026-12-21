import { apiFetch, jsonBody } from "./client";
import type {
  AgentRoleInfo,
  CliName,
  CliQuotaView,
  ModelCatalog,
  NativeSessionItem,
  OrchestratorSettings,
  SlashItem,
  WorkspaceInfo,
} from "./types";

interface Items<T> {
  items: T[];
}

export async function listWorkspaces(): Promise<WorkspaceInfo[]> {
  return (await apiFetch<Items<WorkspaceInfo>>("/api/workspaces")).items;
}

export interface CreateWorkspaceInput {
  name?: string;
  mode?: "create" | "link";
  path?: string;
}

export function createWorkspace(input: string | CreateWorkspaceInput): Promise<WorkspaceInfo> {
  const body = typeof input === "string" ? { name: input } : input;
  return apiFetch<WorkspaceInfo>("/api/workspaces", { method: "POST", body: jsonBody(body) });
}

export function browseDirs(path?: string): Promise<{ current: string; parent: string | null; dirs: { name: string; path: string }[] }> {
  const qs = path ? `?path=${encodeURIComponent(path)}` : "";
  return apiFetch(`/api/fs/dirs${qs}`);
}

export function createDir(parent: string, name: string): Promise<{ path: string }> {
  return apiFetch("/api/fs/dirs", { method: "POST", body: jsonBody({ parent, name }) });
}

export function updateWorkspaceFolder(id: string, input: { name?: string; path: string }): Promise<WorkspaceInfo> {
  return apiFetch<WorkspaceInfo>(`/api/workspaces/${encodeURIComponent(id)}`, { method: "PATCH", body: jsonBody(input) });
}

export function deleteWorkspace(id: string, deleteFiles = false) {
  const qs = deleteFiles ? "?delete_files=true" : "";
  return apiFetch<{ deleted: boolean; cleanup?: { failed: string[] } }>(`/api/workspaces/${encodeURIComponent(id)}${qs}`, { method: "DELETE" });
}

export async function listRoles(workspaceId: string): Promise<AgentRoleInfo[]> {
  const path = `/api/workspaces/${encodeURIComponent(workspaceId)}/roles`;
  return (await apiFetch<Items<AgentRoleInfo>>(path)).items;
}

export async function getSlashItems(workspaceId?: string | null, cli?: string): Promise<SlashItem[]> {
  const q = new URLSearchParams();
  if (workspaceId) q.set("workspace_id", workspaceId);
  if (cli && cli !== "auto") q.set("cli", cli);
  const qs = q.toString();
  return (await apiFetch<Items<SlashItem>>(`/api/slash-items${qs ? `?${qs}` : ""}`)).items;
}

export function getModels(): Promise<ModelCatalog> {
  return apiFetch<ModelCatalog>("/api/models");
}

export function refreshModels(): Promise<ModelCatalog> {
  return apiFetch<ModelCatalog>("/api/models/refresh", { method: "POST" });
}

export async function listNativeSessions(): Promise<NativeSessionItem[]> {
  return (await apiFetch<Items<NativeSessionItem>>("/api/native-sessions")).items;
}

export function getOrchestratorSettings(): Promise<OrchestratorSettings> {
  return apiFetch<OrchestratorSettings>("/api/settings/orchestrator");
}

export function saveOrchestratorSettings(s: OrchestratorSettings): Promise<OrchestratorSettings> {
  return apiFetch<OrchestratorSettings>("/api/settings/orchestrator", {
    method: "PUT",
    body: jsonBody(s),
  });
}

export async function getQuota(): Promise<CliQuotaView[]> {
  return (await apiFetch<Items<CliQuotaView>>("/api/quota")).items;
}

export async function refreshQuota(): Promise<CliQuotaView[]> {
  return (await apiFetch<Items<CliQuotaView>>("/api/quota/refresh", { method: "POST" })).items;
}

export interface UsageBucket {
  cli: CliName;
  model: string;
  runs: number;
  input_tokens: number;
  output_tokens: number;
  cost_micro_usd: number;
}

export interface UsageBreakdown {
  by_cli: UsageBucket[];
  by_model: UsageBucket[];
}

export function getUsageBreakdown(): Promise<UsageBreakdown> {
  return apiFetch<UsageBreakdown>("/api/quota/usage");
}
