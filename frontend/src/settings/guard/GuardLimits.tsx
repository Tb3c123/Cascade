import { useRef } from "react";
import type { ContextGuardConfig } from "../../api";
import { cliLabel } from "../../shared/format";
import { vi } from "../../shared/vi";
import type { EditorProps } from "../editorShared";

const PRESETS = [
  { id: "compact", warn: 6, roll: 8 },
  { id: "standard", warn: 9, roll: 12 },
  { id: "long", warn: 15, roll: 20 },
] as const;
const MEASURED = ["claude", "codex", "agy"] as const;

export function Num(p: {
  label: string;
  value: number;
  onChange: (n: number) => void;
  step?: number;
  min?: number;
  max?: number;
}) {
  return (
    <label className="field">
      {p.label}
      <input
        type="number"
        min={p.min ?? 0}
        max={p.max}
        step={p.step}
        value={Number.isFinite(p.value) ? p.value : 0}
        onChange={(e) => p.onChange(Number(e.target.value))}
      />
    </label>
  );
}

/** Giới hạn lượt (quyết định Wrap-up) và mức nhắc ngữ cảnh. */
export function GuardLimits({ draft, onChange }: EditorProps) {
  const turns = useRef<HTMLDivElement>(null);
  const g = draft.context_guard;
  const guard = (patch: Partial<ContextGuardConfig>) => onChange({ ...draft, context_guard: { ...g, ...patch } });
  const wrapOn = draft.auto_wrap_up === true;
  const preset = PRESETS.find((s) => g.warn_turns === s.warn && g.rollover_turns === s.roll);
  return (
    <section className="settings-card">
      <h3 className="card-title">{vi.settings.tabGuard}</h3>
      <div className="seg" role="radiogroup" aria-label={vi.settings.tabGuard}>
        {PRESETS.map((s) => (
          <button
            key={s.id}
            type="button"
            role="radio"
            aria-checked={preset === s}
            onClick={() => guard({ warn_turns: s.warn, rollover_turns: s.roll })}
          >
            {vi.guardPresets[s.id]}
          </button>
        ))}
        <button
          type="button"
          role="radio"
          aria-checked={!preset}
          onClick={() => turns.current?.querySelector("input")?.focus()}
        >
          {vi.guardPresets.custom}
        </button>
      </div>
      <div className="guard-pair" ref={turns}>
        <Num
          label={vi.settings.warnTurns}
          value={g.warn_turns}
          onChange={(n) => guard({ warn_turns: Math.round(n) })}
        />
        <Num
          label={vi.settings.rolloverTurns}
          value={g.rollover_turns}
          onChange={(n) => guard({ rollover_turns: Math.round(n) })}
        />
      </div>
      <button
        type="button"
        role="switch"
        className="switch-wrap"
        aria-checked={wrapOn}
        onClick={() => onChange({ ...draft, auto_wrap_up: !wrapOn })}
      >
        <span className="switch" />
        {vi.autoWrapUp}
      </button>
      <div className="guard-sub">
        <Num
          label={vi.settings.remindPct}
          min={10}
          max={100}
          step={5}
          value={g.remind_pct}
          onChange={(n) => guard({ remind_pct: Math.round(n) })}
        />
      </div>
      {g.manual_remind ? null : <p className="guard-hint">{vi.settings.remindPreview(g.remind_pct)}</p>}
      <p className="guard-hint">{vi.settings.remindHint}</p>
      <details className="guard-adv">
        <summary>{vi.settings.remindAdvanced}</summary>
        <label className="field-inline">
          <input
            type="checkbox"
            checked={g.manual_remind}
            onChange={(e) => guard({ manual_remind: e.target.checked })}
          />
          {vi.settings.remindManual}
        </label>
        <fieldset className="guard-pair" disabled={!g.manual_remind} style={{ border: 0, margin: 0, padding: 0 }}>
          {MEASURED.map((c) => (
            <Num
              key={c}
              step={50}
              label={cliLabel(c)}
              value={g.remind_tokens[c] / 1000}
              onChange={(n) => guard({ remind_tokens: { ...g.remind_tokens, [c]: Math.round(n * 1000) } })}
            />
          ))}
        </fieldset>
        <p className="guard-hint">{vi.settings.remindManualHint}</p>
      </details>
    </section>
  );
}
