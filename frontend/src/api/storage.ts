import { apiFetch } from "./client";
import type { CliName } from "./types";

export interface Conversation {
  cli: CliName; native_id: string; title: string; project: string | null; modified_at: number; bytes: number;
  tokens: number | null; context_tokens: number | null; thread_id: string | null; thread_title: string | null; from_cascade: boolean;
  lock: "running" | "recent" | "pinned" | "unknown" | null;
}

export interface DeleteOutcome { cli: CliName; native_id: string; ok: boolean; bytes: number; error: string | null }

export const getInventory = () => apiFetch<{ items: Conversation[] }>("/api/storage/inventory");

export const deleteConversations = (items: { cli: CliName; native_id: string }[], unlock: string[], dryRun: boolean) =>
  apiFetch<{ dry_run: boolean; results: DeleteOutcome[] }>("/api/storage/delete", {
    method: "POST", body: JSON.stringify({ items, unlock, dry_run: dryRun }),
  });

export interface ConversationPreview { messages: { role: "user" | "assistant"; text: string }[] }

export const getPreview = (cli: CliName, nativeId: string) =>
  apiFetch<ConversationPreview>(`/api/storage/preview?${new URLSearchParams({ cli, native_id: nativeId })}`);

export type LifecycleStatus = "protected_oracle" | "frozen" | "scheduled" | "active";
export interface LifecycleItem {
  cli: CliName; native_id: string; title: string; kind: string; status: LifecycleStatus; delete_after: number | null; reason: string;
}
export interface LifecycleReport {
  dry_run: boolean;
  summary: { protected_oracle: number; frozen: number; scheduled_cleanup: number; active: number };
  items: LifecycleItem[];
}
export const getStorageLifecycle = () => apiFetch<LifecycleReport>("/api/storage/lifecycle");
