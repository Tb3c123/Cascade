import type { CliName } from "../api/types";

/** Ngưỡng tự làm mới phiên, theo token; `0` = Tự động. */
export type RotateTokens = Record<CliName, number>;

export interface ContextCategory {
  kind: string;
  label: string;
  tokens: number | null;
  pct: number | null;
  /** Có tính vào phần đã dùng hay không (buffer, còn trống thì không). */
  counts: boolean;
}

export interface ContextBreakdown {
  source: "measured" | "estimated";
  measured_at: number | null;
  total: number;
  scaled: boolean;
  categories: ContextCategory[];
}

export interface ContextItem {
  name: string;
  source?: string;
  server?: string;
  tokens?: number;
  note?: string;
}

export interface ContextGroups {
  mcp: ContextItem[];
  skills: ContextItem[];
  plugins: { id: string; name: string; skills_count: number; mcp_count: number }[];
  memory: (ContextItem & { path: string; loaded: boolean })[];
  deferred: ContextItem[];
}

export interface ContextCliDetail {
  cli: CliName;
  has_session: boolean;
  native_id: string | null;
  model: string | null;
  turn_count: number;
  state: "idle" | "running" | "measuring" | "no_session";
  used: number | null;
  window: number;
  window_source: string;
  rotate: { setting: number; limit: number; remaining: number | null };
  last_compacted_at: number | null;
  segment: number | null;
  compact_supported: boolean;
  compact_reason: string | null;
  breakdown: ContextBreakdown | null;
  groups: ContextGroups;
  note: string | null;
}

export interface ContextDetail {
  thread_id: string;
  active_cli: CliName;
  clis: ContextCliDetail[];
}
