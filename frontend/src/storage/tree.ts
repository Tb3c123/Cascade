import type { Conversation } from "../api/storage";

export type Filter = "all" | "orphan" | "old";
export type Sort = "size" | "age";

export const keyOf = (c: Conversation) => `${c.cli}:${c.native_id}`;
export const isOrphan = (c: Conversation) => c.from_cascade && !c.thread_id;

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}

export function visible(items: Conversation[], filter: Filter, sort: Sort): Conversation[] {
  const cutoff = Date.now() / 1000 - 30 * 86_400;
  const kept = items.filter((c) => filter === "all" || (filter === "orphan" ? isOrphan(c) : c.modified_at < cutoff));
  return kept.sort((a, b) => (sort === "size" ? b.bytes - a.bytes : a.modified_at - b.modified_at));
}

export function groupBy<T>(items: T[], key: (t: T) => string): [string, T[]][] {
  const map = new Map<string, T[]>();
  for (const item of items) map.set(key(item), [...(map.get(key(item)) ?? []), item]);
  return [...map];
}

export function totals(items: Conversation[]) {
  const known = items.filter((c) => c.tokens !== null);
  return {
    bytes: items.reduce((s, c) => s + c.bytes, 0),
    tokens: known.length ? known.reduce((s, c) => s + (c.tokens ?? 0), 0) : null,
    orphans: items.filter(isOrphan).length,
  };
}

/** Mục chọn được: không khoá, hoặc ghim đã mở khoá. */
export const selectable = (c: Conversation, unlocked: Set<string>) =>
  c.lock === null || (c.lock === "pinned" && unlocked.has(keyOf(c)));
