import type { CliName, ContextGuardConfig, EffortLevel, OrchestratorSettings, TierName } from "../api";
import { cliLabel } from "../shared/format";
import { vi } from "../shared/vi";
import { RoleRouteEditor } from "./RoleRouteEditor";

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
const MB = 1024 * 1024;
const PRESETS = [
  { id: "compact", warn: 6, roll: 8 },
  { id: "standard", warn: 9, roll: 12 },
  { id: "long", warn: 15, roll: 20 },
] as const;

function Num(p: { label: string; value: number; onChange: (n: number) => void; step?: number }) {
  return (
    <label className="field">
      {p.label}
      <input
        type="number"
        min={0}
        step={p.step}
        value={Number.isFinite(p.value) ? p.value : 0}
        onChange={(e) => p.onChange(Number(e.target.value))}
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
  const mb = (n: number) => Math.round((n / MB) * 10) / 10;
  const wrapOn = draft.auto_wrap_up !== false;

  return (
    <div className="set-grid-2">
      <section className="settings-card">
        <div className="field">
          {vi.settings.rotation}
          {draft.rotation_order.map((c: CliName, i) => (
            <div key={c} className="rot-row">
              <span className={`dot c-${c}`} />
              <span style={{ flex: 1 }}>{cliLabel(c)}</span>
              {([-1, 1] as const).map((d) => (
                <button
                  key={d}
                  type="button"
                  className="btn icon ghost"
                  aria-label={d < 0 ? "↑" : "↓"}
                  disabled={d < 0 ? i === 0 : i === draft.rotation_order.length - 1}
                  onClick={() => move(i, d)}
                >
                  {d < 0 ? "↑" : "↓"}
                </button>
              ))}
            </div>
          ))}
        </div>
        <label className="field-inline">
          <input
            type="checkbox"
            checked={draft.use_agy_3p_pool}
            onChange={(e) => set({ use_agy_3p_pool: e.target.checked })}
          />
          {vi.settings.use3p}
        </label>
        {draft.use_agy_3p_pool && (
          <Num
            label={vi.settings.lowThreshold}
            value={draft.gemini_low_threshold_pct}
            onChange={(n) => set({ gemini_low_threshold_pct: n })}
          />
        )}
        <label className="field">
          {vi.settings.autoMax}
          <select
            value={draft.auto_max_effort}
            onChange={(e) => set({ auto_max_effort: e.target.value as EffortLevel })}
          >
            {EFFORTS.map((o) => (
              <option key={o.id} value={o.id}>
                {o.label}
              </option>
            ))}
          </select>
        </label>
      </section>
      <section className="settings-card">
        <h3 className="card-title">{vi.settings.tabGuard}</h3>
        <div className="seg" role="radiogroup" aria-label={vi.settings.tabGuard}>
          {/* biome-ignore format: keep component <= 145 lines */}
          {PRESETS.map((s) => (
            <button
              key={s.id}
              type="button"
              role="radio"
              aria-checked={g.warn_turns === s.warn && g.rollover_turns === s.roll}
              onClick={() => guard({ warn_turns: s.warn, rollover_turns: s.roll })}
            >
              {vi.guardPresets[s.id]}
            </button>
          ))}
        </div>
        <button
          type="button"
          role="switch"
          className="switch-wrap"
          aria-checked={wrapOn}
          onClick={() => set({ auto_wrap_up: !wrapOn })}
        >
          <span className="switch" />
          {vi.autoWrapUp}
        </button>
        {/* biome-ignore format: keep component <= 145 lines */}
        <details className="guard-adv">
          <summary>{vi.advanced}</summary>
          <Num label={vi.settings.warnTurns} value={g.warn_turns} onChange={(n) => guard({ warn_turns: n })} />
          <Num label={vi.settings.rolloverTurns} value={g.rollover_turns} onChange={(n) => guard({ rollover_turns: n })} />
          <Num step={0.5} label={`${vi.settings.warnBytes} · MB`} value={mb(g.warn_bytes)} onChange={(n) => guard({ warn_bytes: Math.round(n * MB) })} />
          <Num step={0.5} label={`${vi.settings.rolloverBytes} · MB`} value={mb(g.rollover_bytes)} onChange={(n) => guard({ rollover_bytes: Math.round(n * MB) })} />
        </details>
      </section>
      <section className="settings-card" style={{ gridColumn: "1 / -1" }}>
        <details className="guard-adv" style={{ marginTop: 0 }}>
          <summary>Nâng cao: Định tuyến theo vai trò (chỉ chạy khi CLI = Auto)</summary>
          <div style={{ marginTop: 8 }}><RoleRouteEditor draft={draft} onChange={onChange} /></div>
        </details>
      </section>
    </div>
  );
}
