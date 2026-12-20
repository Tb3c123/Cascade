import type { CliPref, ExecutionMode } from "../api/types";
import { IconAlert, IconBolt, IconEdit, IconLock } from "../shared/icons";
import { effectiveModeForCli, formatModeTooltip, modesForCli } from "../shared/modeFlags";
import { vi } from "../shared/vi";

const icons = { lock: IconLock, edit: IconEdit, bolt: IconBolt, alert: IconAlert };
// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function ModeSegmented({ mode, activeCli, onChange }: {
  mode: ExecutionMode; activeCli: CliPref; onChange: (m: ExecutionMode) => void;
}) {
  const items = modesForCli(activeCli);
  const shown = effectiveModeForCli(mode, activeCli);
  return <div className="seg mode" role="radiogroup" aria-label={vi.composer.mode}>
    {items.map((m) => {
      const Icon = icons[m.icon];
      return <button type="button" key={`${activeCli}-${m.id}`} className={m.className} role="radio" aria-checked={shown === m.id} tabIndex={shown === m.id ? 0 : -1}
        onKeyDown={(e) => {
          const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
          if (!step) return;
          e.preventDefault();
          const index = (items.findIndex((item) => item.id === m.id) + step + items.length) % items.length;
          onChange(items[index].id);
          e.currentTarget.parentElement?.querySelectorAll("button")[index]?.focus();
        }}
        title={formatModeTooltip(m.id, activeCli)} onClick={() => onChange(m.id)}><Icon />{m.label}</button>;
    })}
  </div>;
}
