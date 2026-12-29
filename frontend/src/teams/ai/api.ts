// API Teams AI: chính sách và Kill Switch của máy này, dừng AI cả phòng, duyệt kế hoạch.
import { apiFetch, jsonBody } from "../../api/client";
import { type Presence, type RoomTarget, peer } from "../../api/rooms";
import type { RunMode, StartedRun } from "../../api/roomV2";

export interface AiPolicy { presence: Presence; away_plan: boolean; paused: boolean; daily_budget: number; soft_limit: number; hard_cap: number; fail_streak: number; updated_at: number }
export interface AiUsage { used_24h: number; daily_budget: number; soft_limit: number; hard_cap: number; fail_streak: number; running: boolean }
export interface AiPolicyView { policy: AiPolicy; usage: AiUsage }
export type AiPolicyPatch = Partial<Pick<AiPolicy, "presence" | "away_plan" | "paused" | "daily_budget" | "soft_limit" | "hard_cap">>;
export interface HaltState { ai_halted_at: number | null; ai_halted_by: string | null }
export interface PlanRef {
  msg_id: string;
  room_id?: string;
  host_url?: string;
  hold?: string;
  thread_id?: string | null;
  plan_thread_id?: string | null;
  plan_hash?: string | null;
}

const LOCAL = "/api/rooms/local";
const ping = (mid: string) => `${LOCAL}/pings/${encodeURIComponent(mid)}`;

export const getAiPolicy = () => apiFetch<AiPolicyView>(`${LOCAL}/ai-policy`);
export const putAiPolicy = (patch: AiPolicyPatch) => apiFetch<AiPolicyView>(`${LOCAL}/ai-policy`, { method: "PUT", body: jsonBody(patch) });
export const stopLocalAi = () => apiFetch<AiPolicyView>(`${LOCAL}/ai-stop`, { method: "POST" });

export const haltRoom = (t: RoomTarget) => peer<HaltState>(t, "/ai-halt", "POST");
export const resumeRoom = (t: RoomTarget) => peer<HaltState>(t, "/ai-halt", "DELETE");
/** `undefined` = Host bản cũ, không có dừng AI cả phòng. */
export const fetchHalt = async (t: RoomTarget) => (await peer<{ ai_halted_at?: number | null }>(t, "/messages?after_seq=0&limit=1")).ai_halted_at;

/** Kế hoạch chờ duyệt trên máy này (dùng chung cho cả Host và Member, giữ sau khi tải lại trang). */
export const listLocalPlans = () => apiFetch<{ items: PlanRef[] }>(`${LOCAL}/plans`);
export const continuePlan = (mid: string, plan_hash: string, execution_mode: RunMode) =>
  apiFetch<Partial<StartedRun> | null>(`${ping(mid)}/continue`, { method: "POST", body: jsonBody({ plan_hash, execution_mode }) });
export const discardPlan = (mid: string) => apiFetch<void>(`${ping(mid)}/discard`, { method: "POST" });
