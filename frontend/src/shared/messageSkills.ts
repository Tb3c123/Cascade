// Gom và lọc Skill theo tin nhắn/worker (hàm thuần). "Đã đọc" luôn thắng "được giao".
import type { MessageSkill } from "./observability";

export type SkillMap = Record<string, MessageSkill[]>;

const key = (s: MessageSkill) => `${s.worker_id ?? ""}|${s.source}|${s.plugin_id ?? ""}|${s.slug}`;

function dedupeSkills(list: MessageSkill[]) {
  const out = new Map<string, MessageSkill>();
  for (const skill of list) {
    const old = out.get(key(skill));
    if (!old || (old.kind === "assigned" && skill.kind === "read")) out.set(key(skill), skill);
  }
  return [...out.values()];
}

export function mergeSkillMaps(base: SkillMap, more?: SkillMap): SkillMap {
  if (!more) return base;
  const out = { ...base };
  for (const [id, list] of Object.entries(more)) out[id] = dedupeSkills([...(out[id] ?? []), ...list]);
  return out;
}

/** `workerId = null` là Skill của Lead. */
export const skillsFor = (list: MessageSkill[] | undefined, workerId: string | null) =>
  dedupeSkills((list ?? []).filter((s) => (s.worker_id ?? null) === workerId));
