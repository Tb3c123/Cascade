import { apiFetch } from "./client";
import type { CliName } from "./types";

export interface CliUpdateInfo {
  cli: CliName; installed: Record<string, string | null>; latest: string | null;
  update_available: boolean; can_rollback: boolean;
}

export const getUpdates = (force = false) => apiFetch<{ items: CliUpdateInfo[] }>(`/api/updates${force ? "?force=true" : ""}`);
export const runUpdate = (cli: CliName, action: "update" | "rollback") =>
  apiFetch<{ ok: boolean; version: string | null }>(`/api/updates/${cli}/${action}`, { method: "POST" });
