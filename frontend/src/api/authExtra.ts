// Passkey, mã khôi phục và liên kết GitHub/Google (backend `auth_extra`).
import { apiFetch, jsonBody, setCsrfToken } from "./client";
import type { AuthStageResp } from "./types";

export type OAuthProvider = "github" | "google";
type OAuthMode = "link" | "recover";

export interface PasskeyItem { cred_id: string; label: string; created_at: number; last_used_at: number | null }
export interface LinkedAccount { provider: OAuthProvider; handle: string; avatar_url: string | null; linked_at: number }
export interface SecurityOverview {
  passkeys: PasskeyItem[];
  recovery_codes_left: number;
  linked: LinkedAccount[];
  oauth: { github_client_id: string | null; google_client_id: string | null; google_has_secret: boolean };
}
export interface DeviceStart { device_id: string; user_code: string; verification_uri: string; interval: number; expires_in: number }
export type DevicePoll =
  | { status: "pending"; interval: number }
  | { status: "linked"; linked: LinkedAccount }
  | ({ status?: undefined } & AuthStageResp);

const post = <T>(path: string, body?: unknown) =>
  apiFetch<T>(path, { method: "POST", body: body === undefined ? undefined : jsonBody(body) });

export const listSecurity = () => apiFetch<SecurityOverview>("/api/auth/security");
export const deletePasskey = (id: string) =>
  apiFetch<void>(`/api/auth/passkeys/${encodeURIComponent(id)}`, { method: "DELETE" });
export const regenerateRecoveryCodes = () => post<{ codes: string[] }>("/api/auth/recovery/regenerate");

export async function resetWithRecoveryCode(code: string, newPassword: string): Promise<AuthStageResp> {
  const r = await post<AuthStageResp>("/api/auth/recovery/reset", { code, new_password: newPassword });
  setCsrfToken(r.csrf_token);
  return r;
}

export const saveOAuthConfig = (provider: OAuthProvider, clientId: string, clientSecret?: string) =>
  apiFetch<{ ok: boolean }>("/api/auth/oauth/config", {
    method: "PUT",
    body: jsonBody({ provider, client_id: clientId, client_secret: clientSecret || null }),
  });
export const unlinkProvider = (provider: OAuthProvider) =>
  apiFetch<void>(`/api/auth/linked/${provider}`, { method: "DELETE" });

export const startGithubDevice = (mode: OAuthMode) => post<DeviceStart>("/api/auth/github/device/start", { mode });

export async function pollGithubDevice(deviceId: string): Promise<DevicePoll> {
  const r = await post<DevicePoll>("/api/auth/github/device/poll", { device_id: deviceId });
  if (r.status === undefined) setCsrfToken(r.csrf_token);
  return r;
}

export const googleStartUrl = (mode: OAuthMode) => `/api/auth/google/start?mode=${mode}`;
export const googleRedirectUri = () => `${window.location.origin}/api/auth/google/callback`;
