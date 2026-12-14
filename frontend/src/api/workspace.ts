import { apiFetch, jsonBody } from "./client";
import type {
  AgentRoleInfo,
  CliQuotaView,
  ModelCatalog,
  NativeSessionItem,
  OrchestratorSettings,
  SkillItem,
  SlashItem,
  WorkspaceInfo,
} from "./types";

interface Items<T> {
  items: T[];
}

export async function listWorkspaces(): Promise<WorkspaceInfo[]> {
  return (await apiFetch<Items<WorkspaceInfo>>("/api/workspaces")).items;
}

export async function listRoles(workspaceId: string): Promise<AgentRoleInfo[]> {
  const path = `/api/workspaces/${encodeURIComponent(workspaceId)}/roles`;
  return (await apiFetch<Items<AgentRoleInfo>>(path)).items;
}

export async function listSkills(): Promise<SkillItem[]> {
  const { items } = await apiFetch<Items<{ slug: string; category: string; summary: string }>>("/api/skills");
  return items.map(({ slug, category, summary }) => ({ id: slug, title: slug, section: category, summary }));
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
