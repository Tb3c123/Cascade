import { apiFetch, jsonBody } from "../api/client";
import type { CliName } from "../api/types";
import type { ContextCliDetail, ContextDetail, RotateTokens } from "./types";

const base = (id: string) => `/api/threads/${encodeURIComponent(id)}/context-detail`;

export const getContextDetail = (id: string, signal?: AbortSignal) => apiFetch<ContextDetail>(base(id), { signal });

export const measureContext = (id: string, force: boolean, signal?: AbortSignal) =>
  apiFetch<ContextCliDetail>(`${base(id)}/measure`, { method: "POST", body: jsonBody({ cli: "claude", force }), signal });

export const setContextThreshold = (cli: CliName, tokens: number) =>
  apiFetch<{ ok: true; rotate_tokens: RotateTokens }>("/api/settings/context-threshold", {
    method: "PATCH",
    body: jsonBody({ cli, tokens }),
  });
