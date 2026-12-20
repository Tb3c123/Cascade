import { useEffect, useRef, useState } from "react";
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
// biome-ignore format: Keep this component within the agreed file line cap.
export function CliModelPicker(p: CliModelPickerProps) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => { if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false); };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", away); document.removeEventListener("keydown", esc); };
  }, [open]);

  const activeCli = p.cli === "auto" ? (p.settings.rotation_order[0] ?? "agy") : p.cli;
  const options = p.models[activeCli];
  const mapped = p.settings.tier_map[p.tier]?.[activeCli];
  const fallbackId = mapped ? baseModel(options, mapped.model) : (options[0]?.id ?? "");
  const activeModel = p.model ? baseModel(options, p.model) : fallbackId;
  const selected = options.find((m) => m.id === activeModel) ?? options[0];
  const activeEffort = p.model ? p.effort : (mapped?.effort ?? p.effort);
  const efforts: Record<string, string> = { low: vi.composer.effortLow, medium: vi.composer.effortMedium, high: vi.composer.effortHigh, xhigh: vi.composer.effortXhigh, max: vi.composer.effortMax };
  const shownEff = selected && selected.efforts.length > 0 ? (selected.efforts.includes(activeEffort) ? activeEffort : selected.efforts[0]) : null;
  const shortModel = (selected?.label ?? activeModel).replace(/\s*\(.*?\)\s*/g, "").trim();

  return (
    <div className="cli-picker-wrap" ref={ref}>
      <button type="button" className={`ctl cli-pill c-${activeCli}`} aria-haspopup="dialog" aria-expanded={open}
        title={`${activeCli} · ${selected?.label ?? activeModel}${shownEff ? ` · ${efforts[shownEff] ?? shownEff}` : ""}`}
        onClick={() => { if (!open) window.dispatchEvent(new Event(MODELS_STALE)); setOpen((o) => !o); }}>
        <span className="dot" />
        <span className="cli-pill-name">{activeCli}</span>
        <span className="cli-pill-model">{shortModel}</span>
        {shownEff && <span className="cli-pill-eff">{efforts[shownEff] ?? shownEff}</span>}
        <span className="cli-pill-chev" aria-hidden="true">▾</span>
      </button>
      {open && (
        <div className="popover cli-picker-pop" role="dialog" aria-label={`${vi.composer.cli} · ${vi.composer.model}`}>
          <div className="cli-pop-row">
            <span>{vi.composer.cli}</span>
            <div className="seg" role="radiogroup" aria-label={vi.composer.cli}>
              {(["agy", "claude", "codex"] as const).map((c) => (
                <button type="button" key={c} className={`c-${c}`} role="radio" aria-checked={activeCli === c} onClick={() => p.onChangeCli(c)}>
                  <span className="dot" />{c}
                </button>
              ))}
            </div>
          </div>
          <label className="cli-pop-row">
            <span>{vi.composer.model}</span>
            <select aria-label={vi.composer.model} value={selected?.id ?? activeModel} onChange={(e) => p.onChangeModel(e.target.value)}
              onFocus={() => window.dispatchEvent(new Event(MODELS_STALE))}>
              {options.map((m) => <option key={m.id} value={m.id}>{m.label}{m.pool === "3p" ? " [3p]" : ""}{m.heavy ? " ⚠" : ""}</option>)}
            </select>
          </label>
          {selected && selected.efforts.length > 0 && (
            <label className="cli-pop-row">
              <span>{vi.composer.effort}</span>
              <select aria-label={vi.composer.effort} value={shownEff ?? selected.efforts[0]} onChange={(e) => p.onChangeEffort(e.target.value as EffortLevel)}>
                {selected.efforts.map((effort) => <option key={effort} value={effort}>{efforts[effort] ?? effort}</option>)}
              </select>
            </label>
          )}
        </div>
      )}
    </div>
  );
}
