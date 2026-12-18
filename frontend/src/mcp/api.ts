import { apiFetch } from "../api/client";

export type McpCli = "agy" | "claude" | "codex";

export interface McpItem {
  id: string;
  name: string;
  purpose: string;
  kind: "stdio" | "http";
  run: string;
  needs: string;
  license: string;
  secret_label: string | null;
  secret_required: boolean;
  available: boolean;
  enabled: boolean;
  clis: McpCli[];
  hint: string | null;
}

export interface McpView {
  items: McpItem[];
  builtin: { id: string; name: string; purpose: string; enabled: boolean }[];
  warnings?: string[];
}

export interface McpUpdate { enabled?: boolean; clis?: McpCli[]; secret?: string; clear_secret?: boolean }
export interface McpProbe { ok: boolean; tools: string[]; error: string | null }

export const getMcp = () => apiFetch<McpView>("/api/mcp");
export const updateMcp = (id: string, body: McpUpdate) =>
  apiFetch<McpView>(`/api/mcp/${encodeURIComponent(id)}`, { method: "POST", body: JSON.stringify(body) });
export const testMcp = (id: string) => apiFetch<McpProbe>(`/api/mcp/${encodeURIComponent(id)}/test`, { method: "POST" });
