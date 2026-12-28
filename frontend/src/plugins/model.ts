/** Helper thuần cho giao diện plugin (được test trong tests/plugins.test.mjs). */
import type { PluginConflict, PluginDiff, PluginItem, PluginMcpState, PluginSkill } from "./api";

export const SKILL_CLIS = ["agy", "claude", "codex"] as const;
/** 0.39.0: agy chưa hỗ trợ MCP của plugin. */
export const PLUGIN_MCP_CLIS = ["claude", "codex"] as const;

export const shortSha = (sha: string) => sha.slice(0, 7);
export const shortUrl = (url: string) => url.replace(/^https:\/\/(www\.)?/, "").replace(/(\.git)?\/*$/, "");
export const mcpClis = (clis: string[]) => PLUGIN_MCP_CLIS.filter((c) => clis.includes(c));
export const toggle = (list: string[], v: string) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]);
export const validRepoUrl = (url: string) => /^https:\/\/github\.com\/[\w.-]+\/[\w.-]+\/?$/.test(url.trim());
export const validSlug = (s: string) => /^[a-z0-9][a-z0-9-]{0,63}$/.test(s);

export type McpStateKind = "unsupported" | "reapprove" | "on" | "off";
export function mcpStateKind(s: PluginMcpState | undefined): McpStateKind {
  if (!s) return "off";
  if (!s.supported) return "unsupported";
  if (s.needs_reapprove) return "reapprove";
  return s.enabled ? "on" : "off";
}
/** Đã duyệt đúng định nghĩa hiện tại: mới được chạy thử. */
export const isApproved = (s: PluginMcpState | undefined) => !!s?.current_hash && s.approved_hash === s.current_hash;

type RawManifest = PluginItem["manifest"];
type RawStates = PluginItem["mcp_states"] | (PluginMcpState & { name: string })[];
export type RawPlugin = Omit<PluginItem, "manifest" | "mcp_states"> & Partial<RawManifest> & { manifest?: RawManifest; mcp_states?: RawStates };

/** Backend trải phẳng manifest (serde flatten) và trả `mcp_states` dạng mảng; nhận cả dạng lồng và Record. */
export function normalizePlugin(raw: RawPlugin): PluginItem {
  const states = Array.isArray(raw.mcp_states) ? Object.fromEntries(raw.mcp_states.map((s) => [s.name, s])) : raw.mcp_states;
  return { ...raw, manifest: raw.manifest ?? (raw as unknown as RawManifest), mcp_states: states };
}

/** Slug ban đầu theo `name`: skill bị trùng nhận luôn slug gợi ý. */
export function initialSlugs(skills: PluginSkill[], conflicts: PluginConflict[]): Record<string, string> {
  const fix = new Map(conflicts.map((c) => [c.name, c.suggested ?? c.suggestion ?? c.slug]));
  return Object.fromEntries(skills.map((s) => [s.name, fix.get(s.name) ?? s.slug]));
}
export function slugsValid(slugs: Record<string, string>): boolean {
  const all = Object.values(slugs);
  return all.every(validSlug) && new Set(all).size === all.length;
}

export interface DiffRow { sign: "+" | "-" | "~"; name: string }
export function skillDiffRows(d: PluginDiff): DiffRow[] {
  const rows = (sign: DiffRow["sign"], names: string[]) => names.map((name) => ({ sign, name }));
  return [...rows("+", d.skills_added), ...rows("-", d.skills_removed), ...rows("~", d.skills_changed)];
}

/** Biến phải nhập trước khi bật: chưa đặt và ô còn trống. */
export const missingInputs = (s: PluginMcpState, values: Record<string, string>) =>
  s.required_inputs.filter((k) => !s.set_inputs.includes(k) && !values[k]?.trim());
export const filledInputs = (values: Record<string, string>) => Object.fromEntries(Object.entries(values).filter(([, v]) => v.trim()));
