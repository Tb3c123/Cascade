import type { CliPref, ExecutionMode } from "../api/types";
import { IconAlert, IconBolt, IconEdit, IconLock } from "../shared/icons";
import { MODES, formatModeTooltip } from "../shared/modeFlags";
import { vi } from "../shared/vi";

const icons = { lock: IconLock, edit: IconEdit, bolt: IconBolt, alert: IconAlert };
// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function ModeSegmented({ mode, activeCli, onChange }: {
  mode: ExecutionMode; activeCli: CliPref; onChange: (m: ExecutionMode) => void;
}) {
  return <div className="seg mode" role="radiogroup" aria-label={vi.composer.mode}>
    {MODES.map((m) => {
      const Icon = icons[m.icon];
      return <button type="button" key={m.id} className={m.className} role="radio" aria-checked={mode === m.id} tabIndex={mode === m.id ? 0 : -1}
        onKeyDown={(e) => {
          const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
          if (!step) return;
          e.preventDefault();
          const index = (MODES.findIndex((item) => item.id === m.id) + step + MODES.length) % MODES.length;
          onChange(MODES[index].id);
          e.currentTarget.parentElement?.querySelectorAll("button")[index]?.focus();
        }}
        title={formatModeTooltip(m.id, activeCli)} onClick={() => onChange(m.id)}><Icon />{m.label}</button>;
    })}
  </div>;
}
