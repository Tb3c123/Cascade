import type { CliName, EffortLevel, ModelCatalog, TierTarget } from "../api";
import { baseModel, legacyEffort } from "../composer/CliModelPicker";
import { cliLabel } from "../shared/format";
import { vi } from "../shared/vi";
import { EFFORTS, type EditorProps, TIERS } from "./ContextGuardEditor";

const CLIS: CliName[] = ["agy", "claude", "codex"];

export function TierMapEditor({ draft, onChange, models }: EditorProps & { models: ModelCatalog }) {
  const update = (cli: CliName, tier: string, patch: Partial<TierTarget>) => {
    const cur = draft.tier_map[tier]?.[cli] ?? { model: models[cli][0]?.id ?? "", effort: "medium" as EffortLevel };
    const next = { ...draft.tier_map, [tier]: { ...draft.tier_map[tier], [cli]: { ...cur, ...patch } } };
    onChange({ ...draft, tier_map: next });
  };
  return (
    <div>
      {CLIS.map((cli) => (
        <fieldset key={cli} className="settings-card">
          <legend className="pop-head">
            <span className={`dot c-${cli}`} />
            {cliLabel(cli)}
          </legend>
          {TIERS.map((tier) => {
            const t = draft.tier_map[tier]?.[cli];
            const item = models[cli].find((m) => m.id === baseModel(models[cli], t?.model ?? ""));
            const efforts = EFFORTS.filter((e) => !item || item.efforts.includes(e.id));
            const label = vi.tierNames[tier];
            return (
              <div key={tier} className="pop-row tier-row">
                <span>{label}</span>
                <select
                  aria-label={`${cli} ${label} ${vi.composer.model}`}
                  value={item?.id ?? t?.model ?? ""}
                  onChange={(e) => update(cli, tier, { model: e.target.value })}
                >
                  {!item && <option value={t?.model ?? ""}>{t?.model || vi.composer.modelAuto}</option>}
                  {models[cli].map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.label}
                    </option>
                  ))}
                </select>
                {efforts.length > 0 && (
                  <select
                    aria-label={`${cli} ${label} ${vi.composer.effort}`}
                    value={t?.effort ?? legacyEffort(t?.model ?? "") ?? "medium"}
                    onChange={(e) => update(cli, tier, { effort: e.target.value as EffortLevel })}
                  >
                    {efforts.map((o) => (
                      <option key={o.id} value={o.id}>
                        {o.label}
                      </option>
                    ))}
                  </select>
                )}
              </div>
            );
          })}
        </fieldset>
      ))}
    </div>
  );
}
