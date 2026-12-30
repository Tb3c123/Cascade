import { apiFetch, jsonBody } from "../api/client";
import type { FactoryAction, FactorySnapshot, StepEvidence } from "./types";

const base = (threadId: string) => `/api/threads/${encodeURIComponent(threadId)}/factory`;

export const getFactory = (threadId: string) => apiFetch<FactorySnapshot | null>(base(threadId));

export const getStepEvidence = (threadId: string, stepId: string) =>
  apiFetch<StepEvidence>(`${base(threadId)}/steps/${encodeURIComponent(stepId)}/evidence`);

export const sendFactoryAction = (threadId: string, sessionId: string, action: FactoryAction) =>
  apiFetch<FactorySnapshot>(`${base(threadId)}/action`, {
    method: "POST",
    body: jsonBody({ session_id: sessionId, action }),
  });
