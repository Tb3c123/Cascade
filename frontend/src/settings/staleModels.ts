import type { CliName, ModelCatalog, ModelItem, OrchestratorSettings } from "../api";
import { baseModel } from "../composer/CliModelPicker";

/** Một tầng đang trỏ vào model mà CLI đã bỏ, kèm model đề xuất (cùng logic với `stale.rs`). */
export interface StaleModel { tier: string; cli: CliName; model: string; suggest: string | null }

const EFFORT_SUFFIX = /-(low|medium|high|xhigh|max)$/;
const parts = (id: string) => id.replace(EFFORT_SUFFIX, "").split(/[-.]/);
const family = (id: string) => parts(id).filter((p) => !/^\d+$/.test(p)).join("-");
const version = (id: string) => parts(id).filter((p) => /^\d+$/.test(p)).map(Number);
const vendor = (id: string) => id.split("-")[0];

function newer(a: number[], b: number[]): boolean {
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    if ((a[i] ?? -1) !== (b[i] ?? -1)) return (a[i] ?? -1) > (b[i] ?? -1);
  }
  return false;
}

/** Bản mới nhất cùng dòng; không có thì model đầu cùng hãng, cuối cùng là model đầu danh mục. */
export function suggestModel(list: ModelItem[], model: string): string | null {
  const fam = family(model);
  const same = list.filter((m) => family(m.id) === fam);
  const best = same.reduce<ModelItem | null>((acc, m) => (!acc || newer(version(m.id), version(acc.id)) ? m : acc), null);
  return (best ?? list.find((m) => vendor(m.id) === vendor(model)) ?? list[0])?.id ?? null;
}

export function findStale(draft: OrchestratorSettings, models: ModelCatalog): StaleModel[] {
  const out: StaleModel[] = [];
  for (const [tier, map] of Object.entries(draft.tier_map)) {
    for (const [cli, t] of Object.entries(map) as [CliName, { model: string }][]) {
      const list = models[cli] ?? [];
      if (!t?.model || list.length === 0 || list.some((m) => m.id === baseModel(list, t.model))) continue;
      out.push({ tier, cli, model: t.model, suggest: suggestModel(list, t.model) });
    }
  }
  return out;
}
