import type { RoleItem, RoleStage, RoleUpsertReq } from "../../api/roles";
import { STAGES, rolesText as t } from "./text";

/** Bản nháp trong trình sửa: bí danh và skill giữ dạng chuỗi để gõ dấu phẩy tự nhiên. */
export interface RoleDraft extends Omit<RoleUpsertReq, "aliases" | "skills"> {
  id: string;
  aliases: string;
  skills: string;
}

export const utf8Bytes = (text: string) => new TextEncoder().encode(text).length;

export const splitList = (text: string) => [...new Set(text.split(",").map((s) => s.trim()).filter(Boolean))];

export const groupByStage = (items: RoleItem[]): [RoleStage, RoleItem[]][] =>
  STAGES.map((stage) => [stage, items.filter((r) => r.stage === stage)]);

export const emptyDraft = (): RoleDraft => ({
  id: "", name: "", aliases: "", stage: "dev", when: "", description: "", prompt: "",
  cli: "auto", tier: "balanced", permission: "read_only", skills: "", enabled: true,
});

export function toDraft(r: RoleItem): RoleDraft {
  const { id, name, stage, when, description, prompt, cli, tier, permission, enabled } = r;
  return {
    id, name, stage, when, description, prompt, cli, tier, permission, enabled,
    aliases: r.aliases.join(", "),
    skills: r.skills.join(", "),
  };
}

export function toBody({ id: _id, aliases, skills, ...rest }: RoleDraft): RoleUpsertReq {
  return {
    ...rest,
    name: rest.name.trim(),
    aliases: splitList(aliases.replace(/(^|,)\s*@+/g, "$1")),
    skills: splitList(skills),
  };
}

/** Trả thông báo lỗi đầu tiên, hoặc chuỗi rỗng khi lưu được. */
export function draftError(d: RoleDraft, items: RoleItem[], isNew: boolean, maxBytes: number): string {
  if (isNew && !/^[a-z0-9][a-z0-9-]{0,47}$/.test(d.id)) return t.errId;
  if (isNew && items.some((r) => r.id === d.id)) return t.errIdTaken;
  if (!d.name.trim()) return t.errName;
  if (utf8Bytes(d.prompt) > maxBytes) return t.promptTooLong;
  return "";
}

/** Chỉ đặt lại được khi vai mẫu có lớp tùy chỉnh đúng ở phạm vi đang xem. */
export const canReset = (r: RoleItem, workspaceId: string) =>
  r.builtin && r.source === (workspaceId ? "project" : "global");

/** Vai tự tạo chỉ xóa được ở phạm vi đã tạo ra nó. */
export const canDelete = (r: RoleItem, workspaceId: string) =>
  !r.builtin && r.source === (workspaceId ? "project" : "global");
