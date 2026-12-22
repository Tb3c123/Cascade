import type { CliName, TaskRoute, TierName } from "../../api";
import { cliLabel } from "../../shared/format";
import { vi } from "../../shared/vi";
import { type EditorProps, TIERS } from "../editorShared";

type Group = keyof typeof vi.settings.taskGroups;

/** Phải khớp `default_task_routes` trong backend/src/orchestrator/settings/task_routes.rs. */
const STANDARD: Record<Group, TaskRoute> = {
  architecture: { tier: "deep", cli_order: ["claude", "agy", "codex"] },
  backend: { tier: "balanced", cli_order: ["claude", "codex", "agy"] },
  frontend: { tier: "balanced", cli_order: ["claude", "agy", "codex"] },
  qa: { tier: "balanced", cli_order: ["codex", "claude", "agy"] },
  review: { tier: "deep", cli_order: ["claude", "codex", "agy"] },
  docs: { tier: "light", cli_order: ["codex", "agy", "claude"] },
};
const GROUPS = Object.keys(STANDARD) as Group[];

export function TaskRouteEditor({ draft, onChange }: EditorProps) {
  const set = (group: Group, route: TaskRoute) =>
    onChange({ ...draft, task_routes: { ...draft.task_routes, [group]: route } });
  const move = (group: Group, route: TaskRoute, i: number, d: -1 | 1) => {
    const order: CliName[] = [...route.cli_order];
    [order[i], order[i + d]] = [order[i + d], order[i]];
    set(group, { ...route, cli_order: order });
  };

  return (
    <section className="settings-card" style={{ gridColumn: "1 / -1" }}>
      <h3 className="card-title">{vi.settings.taskTitle}</h3>
      <button
        type="button"
        className="btn outline"
        onClick={() => onChange({ ...draft, task_routes: structuredClone(STANDARD) })}
      >
        {vi.settings.taskApply}
      </button>
      <div className="set-grid-2" style={{ marginTop: 12 }}>
        {GROUPS.map((group) => {
          const route = draft.task_routes[group] ?? STANDARD[group];
          const name = vi.settings.taskGroups[group];
          return (
            <div key={group} className="field">
              <strong>{name}</strong>
              <select
                aria-label={`${vi.settings.taskTier} (${name})`}
                value={route.tier}
                onChange={(e) => set(group, { ...route, tier: e.target.value as TierName })}
              >
                {TIERS.map((t) => (
                  <option key={t} value={t}>
                    {vi.tierNames[t]}
                  </option>
                ))}
              </select>
              {route.cli_order.map((c, i) => (
                <div key={c} className="rot-row">
                  <span className={`dot c-${c}`} />
                  <span style={{ flex: 1 }}>{cliLabel(c)}</span>
                  {([-1, 1] as const).map((d) => (
                    <button
                      key={d}
                      type="button"
                      className="btn icon ghost"
                      aria-label={vi.settings.taskMove(cliLabel(c), name, d < 0)}
                      disabled={d < 0 ? i === 0 : i === route.cli_order.length - 1}
                      onClick={() => move(group, route, i, d)}
                    >
                      {d < 0 ? "↑" : "↓"}
                    </button>
                  ))}
                </div>
              ))}
            </div>
          );
        })}
      </div>
    </section>
  );
}
