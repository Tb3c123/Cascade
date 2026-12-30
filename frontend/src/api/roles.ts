import { apiFetch, jsonBody } from "./client";

export type RoleStage = "plan" | "dev" | "qc" | "deliver";
export type RolePermission = "read_only" | "verify" | "write";
type RoleSource = "builtin" | "global" | "project";
export interface RoleItem {
  id: string;
  name: string;
  aliases: string[];
  stage: RoleStage;
  when: string;
  description: string;
  prompt: string;
  cli: "auto" | "agy" | "claude" | "codex";
  tier: "light" | "balanced" | "deep" | "orchestrator";
  permission: RolePermission;
  skills: string[];
  builtin: boolean;
  enabled: boolean;
  source: RoleSource;
  overridden: boolean;
}
export type RoleUpsertReq = Omit<RoleItem, "id" | "builtin" | "source" | "overridden">;
export interface RolesListRes {
  workspace_id: string | null;
  max_prompt_bytes: number;
  items: RoleItem[];
}
interface RolesMutationRes {
  ok: true;
  items: RoleItem[];
}

const url = (tail: string, workspaceId?: string | null) =>
  `/api/roles${tail}${workspaceId ? `?workspace_id=${encodeURIComponent(workspaceId)}` : ""}`;

/** Bộ đệm ngắn cho popup `@`; mọi thao tác ghi đều xóa vì vai toàn cục ảnh hưởng mọi dự án. */
const CACHE_MS = 60_000;
const cache = new Map<string, { at: number; items: Promise<RoleItem[]> }>();

export function listRoles(workspaceId?: string | null): Promise<RolesListRes> {
  return apiFetch<RolesListRes>(url("", workspaceId));
}

export function listRolesCached(workspaceId?: string | null): Promise<RoleItem[]> {
  const key = workspaceId ?? "";
  const hit = cache.get(key);
  if (hit && Date.now() - hit.at < CACHE_MS) return hit.items;
  const items = listRoles(workspaceId).then((res) => res.items);
  cache.set(key, { at: Date.now(), items });
  items.catch(() => cache.delete(key));
  return items;
}

async function write<T>(path: string, init: RequestInit): Promise<T> {
  try {
    return await apiFetch<T>(path, init);
  } finally {
    cache.clear();
  }
}

const one = (id: string) => `/${encodeURIComponent(id)}`;

export const saveRole = (id: string, body: RoleUpsertReq, workspaceId?: string | null) =>
  write<RoleItem>(url(one(id), workspaceId), { method: "PUT", body: jsonBody(body) });

export const deleteRole = (id: string, workspaceId?: string | null) =>
  write<RolesMutationRes>(url(one(id), workspaceId), { method: "DELETE" });

export const resetRoles = (workspaceId?: string | null) =>
  write<RolesMutationRes>(url("/reset", workspaceId), { method: "POST" });
