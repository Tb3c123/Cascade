import { apiFetch, jsonBody } from "../client";
import type { KanboardBoardResp, KanboardComment } from "../types";

interface TaskUpdate {
  project_id: number;
  title?: string;
  description?: string;
  column_id?: number;
}

const base = "/api/kanboard";

export function getKanboardTasks(projectId: number): Promise<KanboardBoardResp> {
  return apiFetch<KanboardBoardResp>(`${base}/tasks?project_id=${projectId}`);
}

export function createKanboardTask(req: TaskUpdate & { title: string }) {
  return apiFetch<unknown>(`${base}/tasks`, { method: "POST", body: jsonBody(req) });
}

export function updateKanboardTask(id: number, req: TaskUpdate) {
  return apiFetch<unknown>(`${base}/tasks/${id}`, { method: "PATCH", body: jsonBody(req) });
}

export async function getKanboardComments(taskId: number): Promise<KanboardComment[]> {
  const result = await apiFetch<KanboardComment[] | { items: KanboardComment[] }>(`${base}/tasks/${taskId}/comments`);
  return Array.isArray(result) ? result : result.items;
}

export function addKanboardComment(taskId: number, text: string) {
  return apiFetch<unknown>(`${base}/tasks/${taskId}/comments`, { method: "POST", body: jsonBody({ content: text }) });
}

export interface KanboardConfigResp {
  configured: boolean;
  url: string;
  user: string;
}

export function getKanboardConfig() {
  return apiFetch<KanboardConfigResp>(`${base}/config`);
}

export function saveKanboardConfig(req: { url: string; user: string; token: string }) {
  return apiFetch<unknown>(`${base}/config`, { method: "PUT", body: jsonBody(req) });
}
