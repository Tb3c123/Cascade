import type { CliName, EffortLevel, ModelCatalog, TierTarget } from "../api";
import { baseModel, legacyEffort } from "../composer/CliModelPicker";
import { cliLabel } from "../shared/format";
import { vi } from "../shared/vi";
import { EFFORTS, type EditorProps, TIERS } from "./ContextGuardEditor";

const CLIS: CliName[] = ["agy", "claude", "codex"];
const RECOMMENDED = {
  light: {
    agy: { model: "gemini-4-hydrogen", effort: "low" },
    claude: { model: "haiku", effort: "low" },
    codex: { model: "gpt-6-luna", effort: "low" },
  },
  balanced: {
    agy: { model: "gemini-4-hydrogen", effort: "medium" },
    claude: { model: "sonnet", effort: "medium" },
    codex: { model: "gpt-6.1-sol", effort: "medium" },
  },
  deep: {
    agy: { model: "gemini-4-neon", effort: "high" },
    claude: { model: "opus", effort: "high" },
    codex: { model: "gpt-6.2-astra", effort: "high" },
  },
  orchestrator: {
    agy: { model: "gemini-pro-orchestrator-neon", effort: "medium" },
    claude: { model: "opus", effort: "medium" },
    codex: { model: "gpt-6.3-astra", effort: "medium" },
  },
} as const;

export function TierMapEditor({ draft, onChange, models }: EditorProps & { models: ModelCatalog }) {
  const update = (cli: CliName, tier: string, patch: Partial<TierTarget>) => {
    const cur = draft.tier_map[tier]?.[cli] ?? { model: models[cli][0]?.id ?? "", effort: "medium" as EffortLevel };
    const next = { ...draft.tier_map, [tier]: { ...draft.tier_map[tier], [cli]: { ...cur, ...patch } } };
    onChange({ ...draft, tier_map: next });
  };
  return (
    <div>
      <div style={{ display: "flex", justifyContent: "flex-end", marginBottom: 8 }}>
        <button
          type="button"
          className="btn ghost"
          onClick={() => onChange({ ...draft, tier_map: structuredClone(RECOMMENDED) as typeof draft.tier_map })}
        >
          {vi.settings.applyRecommended}
        </button>
      </div>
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
