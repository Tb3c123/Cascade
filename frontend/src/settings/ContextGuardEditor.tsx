import type { CliName, ContextGuardConfig, EffortLevel, OrchestratorSettings, TierName } from "../api";
import { cliLabel } from "../shared/format";
import { vi } from "../shared/vi";

export interface EditorProps {
  draft: OrchestratorSettings;
  onChange: (next: OrchestratorSettings) => void;
}

export const TIERS: TierName[] = ["light", "balanced", "deep", "orchestrator"];
export const EFFORTS: { id: EffortLevel; label: string }[] = [
  { id: "low", label: vi.composer.effortLow },
  { id: "medium", label: vi.composer.effortMedium },
  { id: "high", label: vi.composer.effortHigh },
];

function Num({ label, value, onChange }: { label: string; value: number; onChange: (n: number) => void }) {
  return (
    <label className="field">
      {label}
      <input
        type="number"
        min={0}
        value={Number.isFinite(value) ? value : 0}
        onChange={(e) => onChange(Number(e.target.value))}
      />
    </label>
  );
}

export function ContextGuardEditor({ draft, onChange }: EditorProps) {
  const set = (patch: Partial<OrchestratorSettings>) => onChange({ ...draft, ...patch });
  const guard = (patch: Partial<ContextGuardConfig>) => set({ context_guard: { ...draft.context_guard, ...patch } });
  const move = (i: number, d: -1 | 1) => {
    const order = [...draft.rotation_order];
    const j = i + d;
    if (j < 0 || j >= order.length) return;
    [order[i], order[j]] = [order[j], order[i]];
    set({ rotation_order: order });
  };
  const g = draft.context_guard;

  return (
    <div>
      <div className="field">
        {vi.settings.rotation}
        {draft.rotation_order.map((c: CliName, i) => (
          <div key={c} style={{ display: "flex", alignItems: "center", gap: 6 }}>
            <span className={`dot c-${c}`} />
            <span style={{ flex: 1 }}>{cliLabel(c)}</span>
            <button
              type="button"
              className="btn icon ghost"
              aria-label="↑"
              disabled={i === 0}
              onClick={() => move(i, -1)}
            >
              ↑
            </button>
            <button
              type="button"
              className="btn icon ghost"
              aria-label="↓"
              disabled={i === draft.rotation_order.length - 1}
              onClick={() => move(i, 1)}
            >
              ↓
            </button>
          </div>
        ))}
      </div>
      <label className="field" style={{ flexDirection: "row", alignItems: "center" }}>
        <input
          type="checkbox"
          checked={draft.use_agy_3p_pool}
          onChange={(e) => set({ use_agy_3p_pool: e.target.checked })}
        />
        {vi.settings.use3p}
      </label>
      <Num
        label={vi.settings.lowThreshold}
        value={draft.gemini_low_threshold_pct}
        onChange={(n) => set({ gemini_low_threshold_pct: n })}
      />
      <label className="field">
        {vi.settings.autoMax}
        <select value={draft.auto_max_effort} onChange={(e) => set({ auto_max_effort: e.target.value as EffortLevel })}>
          {EFFORTS.map((o) => (
            <option key={o.id} value={o.id}>
              {o.label}
            </option>
          ))}
        </select>
      </label>
      <label className="field">
        {vi.settings.background}
        <select value={draft.background_tier} onChange={(e) => set({ background_tier: e.target.value as TierName })}>
          {TIERS.map((t) => (
            <option key={t} value={t}>
              {t}
            </option>
          ))}
        </select>
      </label>
      <Num label={vi.settings.warnTurns} value={g.warn_turns} onChange={(n) => guard({ warn_turns: n })} />
      <Num label={vi.settings.rolloverTurns} value={g.rollover_turns} onChange={(n) => guard({ rollover_turns: n })} />
      <Num label={vi.settings.warnBytes} value={g.warn_bytes} onChange={(n) => guard({ warn_bytes: n })} />
      <Num label={vi.settings.rolloverBytes} value={g.rollover_bytes} onChange={(n) => guard({ rollover_bytes: n })} />
    </div>
  );
}
