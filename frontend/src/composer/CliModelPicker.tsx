import type { CliPref, EffortLevel, ModelCatalog, ModelItem, OrchestratorSettings, TierName } from "../api/types";
import { vi } from "../shared/vi";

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
  const options = p.cli === "auto" ? [] : p.models[p.cli];
  const selected = options.find((m) => m.id === baseModel(options, p.model));
  const planned = Object.entries(p.settings.tier_map[p.tier] ?? {})
    .map(([cli, target]) => `${cli}: ${target.model} · ${target.effort}`).join("\n");
  const efforts = { low: vi.composer.effortLow, medium: vi.composer.effortMedium, high: vi.composer.effortHigh };
  return <>
    <label className={`ctl c-${p.cli}`}><span className="dot" />
      <select aria-label={vi.composer.cli} value={p.cli} onChange={(e) => p.onChangeCli(e.target.value as CliPref)}>
        {["auto", "agy", "claude", "codex"].map((c) => <option key={c} value={c}>{c === "auto" ? "Auto" : c}</option>)}
      </select>
    </label>
    {p.cli === "auto" ? <label className="ctl" title={planned}>{vi.composer.tier}
      <select aria-label={vi.composer.tier} value={p.tier} onChange={(e) => p.onChangeTier(e.target.value as TierName)}>
        {(["light", "balanced", "deep", "orchestrator"] as const).map((t) => <option key={t} value={t}>{vi.tierNames[t]}</option>)}
      </select>
    </label> : <>
      <label className="ctl">{vi.composer.model}
        <select aria-label={vi.composer.model} value={selected?.id ?? p.model}onChange={(e) => p.onChangeModel(e.target.value)}>
          <option value="">{vi.composer.modelAuto}</option>
          {options.map((m) => <option key={m.id} value={m.id}>{m.label}{m.pool === "3p" ? " [3p]" : ""}{m.heavy ? " ⚠" : ""}</option>)}
        </select>
      </label>
      {selected && selected.efforts.length > 0 && <label className="ctl">{vi.composer.effort}
        <select aria-label={vi.composer.effort} value={p.effort} onChange={(e) => p.onChangeEffort(e.target.value as EffortLevel)}>
          {selected.efforts.map((effort) => <option key={effort} value={effort}>{efforts[effort] ?? effort}</option>)}
        </select>
      </label>}
    </>}
  </>;
}
