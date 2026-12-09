import type { CliName, EffortLevel, ModelCatalog, TierTarget } from "../api";
import { cliLabel } from "../shared/format";
import { vi } from "../shared/vi";
import { EFFORTS, type EditorProps, TIERS } from "./ContextGuardEditor";

const CLIS: CliName[] = ["agy", "claude", "codex"];

export function TierMapEditor({ draft, onChange, models }: EditorProps & { models: ModelCatalog }) {
  const update = (cli: CliName, tier: string, patch: Partial<TierTarget>) => {
    const cur = draft.tier_map[cli]?.[tier] ?? { model: models[cli][0]?.id ?? "", effort: "medium" as EffortLevel };
    const next = { ...draft.tier_map, [cli]: { ...draft.tier_map[cli], [tier]: { ...cur, ...patch } } };
    onChange({ ...draft, tier_map: next });
  };
  return (
    <div>
      {CLIS.map((cli) => (
        <fieldset key={cli} style={{ border: 0, padding: 0, margin: "0 0 14px" }}>
          <legend className="pop-head">
            <span className={`dot c-${cli}`} />
            {cliLabel(cli)}
          </legend>
          {TIERS.map((tier) => {
            const t = draft.tier_map[cli]?.[tier];
            const item = models[cli].find((m) => m.id === t?.model);
            const efforts = EFFORTS.filter((e) => !item || item.efforts.includes(e.id));
            return (
              <div
                key={tier}
                className="pop-row"
                style={{ gridTemplateColumns: "88px 1fr 84px", alignItems: "center" }}
              >
                <span>{tier}</span>
                <select
                  aria-label={`${cli} ${tier} ${vi.composer.model}`}
                  value={t?.model ?? ""}
                  onChange={(e) => update(cli, tier, { model: e.target.value })}
                >
                  {!item && <option value={t?.model ?? ""}>{t?.model || vi.composer.modelAuto}</option>}
                  {models[cli].map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.label}
                    </option>
                  ))}
                </select>
                <select
                  aria-label={`${cli} ${tier} ${vi.composer.effort}`}
                  value={t?.effort ?? "medium"}
                  onChange={(e) => update(cli, tier, { effort: e.target.value as EffortLevel })}
                >
                  {efforts.map((o) => (
                    <option key={o.id} value={o.id}>
                      {o.label}
                    </option>
                  ))}
                </select>
              </div>
            );
          })}
        </fieldset>
      ))}
    </div>
  );
}
