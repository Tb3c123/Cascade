// Logic thuần của hộp nhập JSON: lựa chọn ban đầu, đổi mã, kiểm mã trước khi gửi.
import type { McpImportItem, McpImportPreview } from "./api";
import { importVi as t } from "./text";

export interface Pick { key: string; id: string; on: boolean }

const ID = /^[a-z0-9_-]{2,32}$/;

/** Mục sẵn sàng được chọn sẵn; mục trùng mã (đổi được) mặc định bỏ, điền sẵn mã gợi ý. */
export const initialPicks = (p: McpImportPreview): Pick[] => [
  ...p.ready.map((r) => ({ key: r.key, id: r.id, on: true })),
  ...p.skipped.filter((s) => s.can_rename).map((s) => ({ key: s.key, id: s.suggested_id, on: false })),
];

export const setPick = (picks: Pick[], key: string, patch: Partial<Omit<Pick, "key">>): Pick[] =>
  picks.map((x) => (x.key === key ? { ...x, ...patch } : x));

export const chosenItems = (picks: Pick[]): McpImportItem[] =>
  picks.filter((x) => x.on).map((x) => ({ key: x.key, id: x.id.trim() }));

export function picksError(items: McpImportItem[]): string {
  if (items.some((x) => !ID.test(x.id))) return t.badId;
  return new Set(items.map((x) => x.id)).size < items.length ? t.dupId : "";
}
