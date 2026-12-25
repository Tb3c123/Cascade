import { apiFetch, jsonBody } from "../client";
import type { CliPref, ExecutionMode, TierName } from "../types";

export type ThreadMode = "new" | "reuse";

export interface ScheduleItem {
  id: string;
  title: string;
  workspace_id: string | null;
  thread_id: string | null;
  thread_mode: ThreadMode;
  cli: CliPref;
  tier: TierName;
  execution_mode: ExecutionMode;
  prompt: string;
  room_id?: string;
  agent_id?: string;
  cron_expr: string | null;
  run_once_at: number | null;
  enabled: boolean;
  next_run_at: number | null;
  last_run_at: number | null;
  last_status: string | null;
  last_thread_id: string | null;
  last_error: string | null;
  fail_streak: number;
  max_runs: number | null;
  run_count: number;
  created_at: number;
  updated_at: number;
}

export interface ScheduleRun {
  id: string;
  schedule_id: string;
  thread_id: string | null;
  status: string;
  error: string | null;
  summary?: string;
  started_at: number;
  finished_at: number | null;
}

export interface ScheduleDraft {
  title: string;
  workspace_id: string | null;
  thread_mode: ThreadMode;
  cli: CliPref;
  tier: TierName;
  execution_mode: ExecutionMode;
  prompt: string;
  cron_expr: string | null;
  run_once_at: number | null;
  /** Khác rỗng: đến giờ tạo Issue trong phòng; gửi chuỗi rỗng để bỏ gắn. */
  room_id?: string;
  agent_id?: string;
  enabled?: boolean;
  max_runs?: number | null;
}

export async function listSchedules(): Promise<ScheduleItem[]> {
  const data = await apiFetch<{ items: ScheduleItem[] }>("/api/schedules");
  return data.items ?? [];
}

export async function createSchedule(draft: ScheduleDraft): Promise<ScheduleItem> {
  const data = await apiFetch<{ item: ScheduleItem }>("/api/schedules", { method: "POST", body: jsonBody(draft) });
  return data.item;
}

export async function updateSchedule(id: string, patch: Partial<ScheduleDraft>): Promise<ScheduleItem> {
  const data = await apiFetch<{ item: ScheduleItem }>(`/api/schedules/${encodeURIComponent(id)}`, { method: "PATCH", body: jsonBody(patch) });
  return data.item;
}

export async function deleteSchedule(id: string): Promise<void> {
  await apiFetch(`/api/schedules/${encodeURIComponent(id)}`, { method: "DELETE" });
}

export async function runScheduleNow(id: string): Promise<{ ok: boolean; thread_id?: string | null }> {
  return apiFetch(`/api/schedules/${encodeURIComponent(id)}/run`, { method: "POST" });
}

export async function listScheduleRuns(id: string): Promise<ScheduleRun[]> {
  const data = await apiFetch<{ items: ScheduleRun[] }>(`/api/schedules/${encodeURIComponent(id)}/runs`);
  return data.items ?? [];
}
