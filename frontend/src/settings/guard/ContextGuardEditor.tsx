import type { CliName, EffortLevel, OrchestratorSettings } from "../../api";
import { cliLabel } from "../../shared/format";
import { vi } from "../../shared/vi";
import { GuardLimits, Num } from "./GuardLimits";
import { RoleRouteEditor } from "./RoleRouteEditor";
import { TaskRouteEditor } from "./TaskRouteEditor";
import { EFFORTS, type EditorProps } from "../editorShared";

export function ContextGuardEditor({ draft, onChange }: EditorProps) {
  const set = (patch: Partial<OrchestratorSettings>) => onChange({ ...draft, ...patch });
  const move = (i: number, d: -1 | 1) => {
    const order = [...draft.rotation_order];
    const j = i + d;
    if (j < 0 || j >= order.length) return;
    [order[i], order[j]] = [order[j], order[i]];
    set({ rotation_order: order });
  };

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
        <Num
          label={vi.settings.quotaRotate}
          min={10}
          max={100}
          value={draft.quota_rotate_pct}
          onChange={(n) => set({ quota_rotate_pct: Math.round(n) })}
        />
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
      <GuardLimits draft={draft} onChange={onChange} />
      <TaskRouteEditor draft={draft} onChange={onChange} />
      <section className="settings-card" style={{ gridColumn: "1 / -1" }}>
        <details className="guard-adv" style={{ marginTop: 0 }}>
          <summary>Nâng cao: Định tuyến theo vai trò (chỉ chạy khi CLI = Auto)</summary>
          <div style={{ marginTop: 8 }}>
            <RoleRouteEditor draft={draft} onChange={onChange} />
          </div>
        </details>
      </section>
    </div>
  );
}
