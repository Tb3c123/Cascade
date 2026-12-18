import { apiFetch } from "../api/client";
import type { CliName } from "../api";

export interface AuthState {
  cli: CliName;
  /** `null`: không rõ (thiếu CLI, quá giờ). */
  logged_in: boolean | null;
  method: "subscription" | "api_key" | null;
  plan: string | null;
  error: string | null;
}

export interface CodexLoginView {
  state: "idle" | "starting" | "waiting" | "done" | "failed" | "cancelled";
  url: string | null;
  code: string | null;
  expires_at: number | null;
  message: string | null;
}

export const getCliAuth = (force: boolean) => apiFetch<{ items: AuthState[] }>(`/api/cli/auth?force=${force}`);
export const getCodexLogin = () => apiFetch<CodexLoginView>("/api/cli/auth/codex/login");
export const startCodexLogin = (confirm: boolean) =>
  apiFetch<CodexLoginView>("/api/cli/auth/codex/login", { method: "POST", body: JSON.stringify({ confirm }) });
export const cancelCodexLogin = () => apiFetch<CodexLoginView>("/api/cli/auth/codex/login/cancel", { method: "POST" });
