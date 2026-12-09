import { apiFetch, jsonBody, setCsrfToken } from "./client";
import type { AuthMe, AuthStageResp, HealthInfo } from "./types";

export function getHealth(): Promise<HealthInfo> {
  return apiFetch<HealthInfo>("/api/health");
}

export async function getMe(): Promise<AuthMe> {
  const me = await apiFetch<AuthMe>("/api/auth/me");
  if (me.csrf_token) setCsrfToken(me.csrf_token);
  return me;
}

async function track(p: Promise<AuthStageResp>): Promise<AuthStageResp> {
  const r = await p;
  setCsrfToken(r.csrf_token);
  return r;
}

export function setupAuth(password: string): Promise<AuthStageResp> {
  return track(apiFetch<AuthStageResp>("/api/auth/setup", { method: "POST", body: jsonBody({ password }) }));
}

export function loginAuth(password: string): Promise<AuthStageResp> {
  return track(apiFetch<AuthStageResp>("/api/auth/login", { method: "POST", body: jsonBody({ password }) }));
}

export function verifyTotp(code: string): Promise<AuthStageResp> {
  return track(apiFetch<AuthStageResp>("/api/auth/verify-totp", { method: "POST", body: jsonBody({ code }) }));
}

export async function logout(): Promise<void> {
  try {
    await apiFetch<void>("/api/auth/logout", { method: "POST" });
  } finally {
    setCsrfToken(null);
  }
}

export async function logoutAll(): Promise<void> {
  try {
    await apiFetch<void>("/api/auth/logout-all", { method: "POST" });
  } finally {
    setCsrfToken(null);
  }
}
