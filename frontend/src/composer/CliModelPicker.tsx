import type { CliPref, EffortLevel, ModelCatalog, ModelItem, OrchestratorSettings, TierName } from "../api/types";
import { vi } from "../shared/vi";
import { MODELS_STALE } from "../useAppData";

export interface CliModelPickerProps {
  cli: CliPref;
  tier: TierName;
  model: string;
  effort: EffortLevel;
  models: ModelCatalog;
  settings: OrchestratorSettings;
  onChangeCli: (c: CliPref) => void;
  onChangeTier: (t: TierName) => void;
  onChangeModel: (m: string) => void;
  onChangeEffort: (e: EffortLevel) => void;
}
const LEGACY = /-(low|medium|high|xhigh)(?=$|-)/;
/** Chuẩn hóa id agy cũ (vd gemini-4-hydrogen-medium) về model gốc để khớp catalog. */
export const baseModel = (items: ModelItem[], id: string) =>
  items.some((m) => m.id === id) ? id : id.replace(LEGACY, "");
export const legacyEffort = (id: string) => id.match(LEGACY)?.[1] as EffortLevel | undefined;
// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function CliModelPicker(p: CliModelPickerProps) {
  const activeCli = p.cli === "auto" ? (p.settings.rotation_order[0] ?? "agy") : p.cli;
  const options = p.models[activeCli];
  const mapped = p.settings.tier_map[p.tier]?.[activeCli];
  const fallbackId = mapped ? baseModel(options, mapped.model) : (options[0]?.id ?? "");
  const activeModel = p.model ? baseModel(options, p.model) : fallbackId;
  const selected = options.find((m) => m.id === activeModel) ?? options[0];
  const activeEffort = p.model ? p.effort : (mapped?.effort ?? p.effort);
  const efforts: Record<string, string> = { low: vi.composer.effortLow, medium: vi.composer.effortMedium, high: vi.composer.effortHigh, xhigh: vi.composer.effortXhigh, max: vi.composer.effortMax };
  return <>
    <label className={`ctl c-${activeCli}`}><span className="dot" />
      <select aria-label={vi.composer.cli} value={activeCli} onChange={(e) => p.onChangeCli(e.target.value as CliPref)}>
        {(["agy", "claude", "codex"] as const).map((c) => <option key={c} value={c}>{c}</option>)}
      </select>
    </label>
    <label className="ctl">{vi.composer.model}
      <select aria-label={vi.composer.model} value={selected?.id ?? activeModel} onChange={(e) => p.onChangeModel(e.target.value)}
        onFocus={() => window.dispatchEvent(new Event(MODELS_STALE))}>
        {options.map((m) => <option key={m.id} value={m.id}>{m.label}{m.pool === "3p" ? " [3p]" : ""}{m.heavy ? " ⚠" : ""}</option>)}
      </select>
    </label>
    {selected && selected.efforts.length > 0 && <label className="ctl">{vi.composer.effort}
      <select aria-label={vi.composer.effort} value={selected.efforts.includes(activeEffort) ? activeEffort : selected.efforts[0]}
        onChange={(e) => p.onChangeEffort(e.target.value as EffortLevel)}>
        {selected.efforts.map((effort) => <option key={effort} value={effort}>{efforts[effort] ?? effort}</option>)}
      </select>
    </label>}
  </>;
}
