import { apiFetch } from "../api/client";

export type SkillCli = "agy" | "claude" | "codex";
export interface SkillCompat { valid: boolean; warnings: string[]; claude_only: string[] }
export interface CustomSkillItem {
  slug: string; name: string; description: string; clis: string[]; enabled: boolean;
  source_url?: string | null; updated_at: number; compat: SkillCompat;
}
export interface CustomSkillDetail extends CustomSkillItem { content: string }
export interface SkillsIndex { index_hint: boolean; items: CustomSkillItem[] }
export interface SkillSave { slug: string; content: string; clis?: SkillCli[]; enabled?: boolean; source_url?: string; create?: boolean }
const path = (slug: string) => `/api/skills/${encodeURIComponent(slug)}`;
export const getSkills = () => apiFetch<SkillsIndex>("/api/skills");
export const getSkill = (slug: string) => apiFetch<CustomSkillDetail>(path(slug));
export const saveSkill = (body: SkillSave) => apiFetch<SkillsIndex>("/api/skills", { method: "POST", body: JSON.stringify(body) });
export const updateSkill = (slug: string, body: { enabled?: boolean; clis?: SkillCli[] }) => apiFetch<SkillsIndex>(path(slug), { method: "PATCH", body: JSON.stringify(body) });
export const removeSkill = (slug: string) => apiFetch<SkillsIndex>(path(slug), { method: "DELETE" });
export const saveSkillSettings = (index_hint: boolean) => apiFetch<{ index_hint: boolean }>("/api/skills/settings", { method: "POST", body: JSON.stringify({ index_hint }) });
export const fetchSkill = (url: string) => apiFetch<{ suggested_slug: string; content: string; source_url: string; compat: SkillCompat }>("/api/skills/fetch", { method: "POST", body: JSON.stringify({ url }) });
