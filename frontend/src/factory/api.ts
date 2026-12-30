import { apiFetch, jsonBody } from "../api/client";
import type { DispatchBody, DispatchResp, FactoryDispatchCard } from "./dispatchTypes";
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

/** Chuyển kế hoạch chờ duyệt sang Thread Factory; cây mã bận thì ném `ApiError` mã `factory_tree_busy`. */
export const dispatchFactory = (threadId: string, body: DispatchBody) =>
  apiFetch<DispatchResp>(`${base(threadId)}/dispatch`, { method: "POST", body: jsonBody(body) });

export const getFactoryDispatches = (threadId: string) =>
  apiFetch<FactoryDispatchCard[]>(`/api/threads/${encodeURIComponent(threadId)}/dispatches`);
