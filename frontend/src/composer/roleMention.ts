import type { RoleItem } from "../api/roles";
import type { FileSearchItem } from "../api";

export type MentionOption = { kind: "role"; role: RoleItem } | { kind: "file"; item: FileSearchItem };

/** Tên gọi chèn vào ô soạn: bí danh đầu tiên, không có thì id. */
export const roleHandle = (r: RoleItem) => r.aliases[0]?.replace(/^@+/, "") || r.id;

/** Vai đang bật khớp id, bí danh hoặc tên; truy vấn rỗng trả hết. */
export function filterRoles(roles: RoleItem[], query: string): RoleItem[] {
  const q = query.toLowerCase();
  return roles.filter((r) => r.enabled && [r.id, r.name, ...r.aliases].some((s) => s.toLowerCase().includes(q)));
}

/** Vai đứng trước, tệp và thư mục đứng sau: cùng một danh sách cho phím mũi tên. */
export const mergeOptions = (roles: RoleItem[], files: FileSearchItem[], query: string): MentionOption[] => [
  ...filterRoles(roles, query).map((role) => ({ kind: "role" as const, role })),
  ...files.map((item) => ({ kind: "file" as const, item })),
];
