import { apiFetch } from "../api/client";

export type McpCli = "agy" | "claude" | "codex";
export const MCP_CLIS: McpCli[] = ["agy", "claude", "codex"];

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

/** MCP tùy chỉnh. API không trả khóa; giá trị env luôn là dấu giữ nguyên `•••`. */
export interface McpCustom {
  id: string;
  name: string;
  kind: "stdio" | "http";
  url: string;
  command: string;
  args: string[];
  env: Record<string, string>;
  secret_header: string | null;
  secret_prefix: string | null;
  secret_env: string | null;
  takes_secret: boolean;
  has_secret: boolean;
  hint: string | null;
  enabled: boolean;
  clis: McpCli[];
}

export interface McpExternal { name: string; kind: string; clis: McpCli[]; source: string }

export interface McpView {
  items: McpItem[];
  custom: McpCustom[];
  external?: McpExternal[];
  builtin: { id: string; name: string; purpose: string; enabled: boolean }[];
  warnings?: string[];
}

export interface McpUpdate { enabled?: boolean; clis?: McpCli[]; secret?: string; clear_secret?: boolean }
export interface McpProbe { ok: boolean; tools: string[]; error: string | null }
export type McpCustomIn = McpUpdate & Partial<Omit<McpCustom, "takes_secret" | "has_secret" | "hint">> & {
  id: string;
  create?: boolean;
};

const at = (id: string) => encodeURIComponent(id);
export const getMcp = () => apiFetch<McpView>("/api/mcp");
export const updateMcp = (id: string, body: McpUpdate) =>
  apiFetch<McpView>(`/api/mcp/${at(id)}`, { method: "POST", body: JSON.stringify(body) });
export const testMcp = (id: string) => apiFetch<McpProbe>(`/api/mcp/${at(id)}/test`, { method: "POST" });
export const saveCustomMcp = (body: McpCustomIn) =>
  apiFetch<McpView>("/api/mcp/custom", { method: "POST", body: JSON.stringify(body) });
export const deleteCustomMcp = (id: string) => apiFetch<McpView>(`/api/mcp/custom/${at(id)}`, { method: "DELETE" });
