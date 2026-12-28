import { apiFetch } from "../api/client";

export type McpCli = "agy" | "claude" | "codex";
export const MCP_CLIS: McpCli[] = ["agy", "claude", "codex"];

/** Trường backend gắn thêm cho mỗi mục trong danh mục (preset lẫn tùy chỉnh). */
export interface McpStatus {
  has_env?: boolean;
  env_encrypted?: boolean;
  env_error?: boolean;
  compat?: { ok: boolean; warnings: { cli: string; code: string; message: string }[] };
  last_probe?: McpLastProbe | null;
}
export interface McpLastProbe { ok: boolean; tools: string[] | number; duration_ms: number; tested_at: number; slow_codex: boolean }

export interface McpItem extends McpStatus {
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
export interface McpCustom extends McpStatus {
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

/** MCP của plugin: chỉ đọc ở tab MCP, duyệt trong thẻ plugin. */
export interface McpFromPlugin {
  id: string; name: string; plugin_id: string; plugin_name: string; kind: string;
  enabled: boolean; clis: McpCli[]; needs_reapprove: boolean;
}

export interface McpView {
  plugin_mcp?: McpFromPlugin[];
  items: McpItem[];
  custom: McpCustom[];
  external?: McpExternal[];
  builtin: { id: string; name: string; purpose: string; enabled: boolean }[];
  warnings?: string[];
}

/** `force`: người dùng đã đồng ý dù trùng tên MCP cài ngoài (backend trả 409 nếu thiếu). */
export interface McpUpdate { enabled?: boolean; clis?: McpCli[]; secret?: string; clear_secret?: boolean; force?: boolean }
export interface McpProbe {
  ok: boolean;
  tools: string[] | number;
  duration_ms?: number;
  tested_at?: number;
  slow_codex?: boolean;
  error?: string | null;
}
export interface McpImportReady {
  key: string; id: string; label: string; transport: string; env_keys: string[];
  has_header: boolean; ignored_fields: string[]; token_warnings: { kind: string; location: string }[];
}
export interface McpImportSkipped { key: string; suggested_id: string; reason: string; can_rename: boolean }
export interface McpImportPreview { ready: McpImportReady[]; skipped: McpImportSkipped[] }
export interface McpImportItem { key: string; id: string }
export type McpCustomIn = McpUpdate & Partial<Omit<McpCustom, "takes_secret" | "has_secret" | "hint" | keyof McpStatus>> & {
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
export const previewMcpImport = (json: string) =>
  apiFetch<McpImportPreview>("/api/mcp/import/preview", { method: "POST", body: JSON.stringify({ json }) });
export const applyMcpImport = (json: string, items: McpImportItem[]) =>
  apiFetch<{ imported: string[]; catalog: McpView }>("/api/mcp/import/apply", { method: "POST", body: JSON.stringify({ json, items }) });
