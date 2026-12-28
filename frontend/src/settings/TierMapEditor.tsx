import { useState } from "react";
import type { CliName, EffortLevel, ModelCatalog, OrchestratorSettings, TierTarget } from "../api";
import type { UsageBreakdown } from "../api/workspace";
import { baseModel, legacyEffort } from "../composer/CliModelPicker";
import { cliLabel } from "../shared/format";
import { vi } from "../shared/vi";
import { fmtTok, fmtUsd } from "./SettingsOverview";
import { StaleModelsCard } from "./StaleModelsCard";
import { EFFORTS, type EditorProps, TIERS } from "./editorShared";

const CLIS: CliName[] = ["agy", "claude", "codex"];
const shortLabel = (label: string) => label.replace(/\s*\([^)]*\)\s*/g, "").trim();
const RECOMMENDED = {
  light: { agy: { model: "gemini-4-hydrogen", effort: "low" }, claude: { model: "haiku", effort: "low" }, codex: { model: "gpt-6-luna", effort: "low" } },
  balanced: { agy: { model: "gemini-4-hydrogen", effort: "medium" }, claude: { model: "sonnet", effort: "medium" }, codex: { model: "gpt-6-luna", effort: "medium" } },
  deep: { agy: { model: "gemini-4-neon", effort: "high" }, claude: { model: "opus", effort: "high" }, codex: { model: "gpt-6-luna", effort: "high" } },
  orchestrator: { agy: { model: "gemini-pro-orchestrator-neon", effort: "medium" }, claude: { model: "opus", effort: "medium" }, codex: { model: "gpt-6-luna", effort: "medium" } },
} as const;

export function TierMapEditor({ draft, onChange, models, usage, onApplySave }: EditorProps & {
  models: ModelCatalog;
  usage: UsageBreakdown | null;
  onApplySave?: (next: OrchestratorSettings) => Promise<void>;
}) {
  const [filterCli, setFilterCli] = useState<"all" | CliName>("all");
  const update = (cli: CliName, tier: string, patch: Partial<TierTarget>) => {
    const cur = draft.tier_map[tier]?.[cli] ?? { model: models[cli][0]?.id ?? "", effort: "medium" as EffortLevel };
    onChange({ ...draft, tier_map: { ...draft.tier_map, [tier]: { ...draft.tier_map[tier], [cli]: { ...cur, ...patch } } } });
  };
  const byCli = Object.fromEntries((usage?.by_cli ?? []).map((r) => [r.cli, r]));
  const rows = (usage?.by_model ?? []).filter((r) => filterCli === "all" || r.cli === filterCli);

  return (
    <div>
      <div className="usage-head">
        <span style={{ fontSize: "var(--fs-xs)", color: "var(--text-3)" }}>
          Dùng khi Auto xoay vòng, failover hoặc làm mặc định khi đổi CLI. Model chọn tay ở ô chat luôn ưu tiên hơn.
        </span>
        <button type="button" className="btn ghost" onClick={() => onChange({ ...draft, tier_map: structuredClone(RECOMMENDED) as typeof draft.tier_map })}>
          {vi.settings.applyRecommended}
        </button>
      </div>
      <StaleModelsCard draft={draft} models={models} onChange={onChange} onApplySave={onApplySave} />
      <div className="tier-matrix" style={{ marginBottom: 12 }}>
        {CLIS.map((cli) => {
          const stat = byCli[cli];
          return (
            <fieldset key={cli} className="settings-card">
              <legend className="pop-head" style={{ width: "100%", marginBottom: 6 }}>
                <span className={`dot c-${cli}`} />{cliLabel(cli)}
                {stat && <span className="tier-usage-pill">{stat.runs} lượt · {fmtTok(stat.input_tokens + stat.output_tokens)}</span>}
              </legend>
              {TIERS.map((tier) => {
                const t = draft.tier_map[tier]?.[cli];
                const item = models[cli].find((m) => m.id === baseModel(models[cli], t?.model ?? ""));
                const efforts = EFFORTS.filter((e) => !item || item.efforts.includes(e.id));
                const label = vi.tierNames[tier];
                return (
                  <div key={tier} className="pop-row tier-row">
                    <span>{label}</span>
                    <select aria-label={`${cli} ${label} ${vi.composer.model}`} value={item?.id ?? t?.model ?? ""} onChange={(e) => update(cli, tier, { model: e.target.value })}>
                      {!item && <option value={t?.model ?? ""}>{t?.model || vi.composer.modelAuto}</option>}
                      {models[cli].map((m) => <option key={m.id} value={m.id}>{shortLabel(m.label)}</option>)}
                    </select>
                    {efforts.length > 0 && (
                      <select className="tier-eff" aria-label={`${cli} ${label} ${vi.composer.effort}`} value={t?.effort ?? legacyEffort(t?.model ?? "") ?? "medium"} onChange={(e) => update(cli, tier, { effort: e.target.value as EffortLevel })}>
                        {efforts.map((o) => <option key={o.id} value={o.id}>{o.label}</option>)}
                      </select>
                    )}
                  </div>
                );
              })}
            </fieldset>
          );
        })}
      </div>
      <section className="settings-card" style={{ marginBottom: 0 }}>
        <div className="usage-head">
          <h3 className="card-title" style={{ margin: 0 }}>Usage tiêu hao theo CLI &amp; Model</h3>
          <div className="seg" role="tablist" aria-label="Lọc CLI" style={{ marginBottom: 0 }}>
            {(["all", ...CLIS] as const).map((c) => (
              <button key={c} type="button" role="tab" aria-checked={filterCli === c} aria-selected={filterCli === c} onClick={() => setFilterCli(c)}>
                {c === "all" ? "Tất cả" : c}
              </button>
            ))}
          </div>
        </div>
        {rows.length === 0 ? <p className="ov-empty">Chưa có bản ghi usage.</p> : (
          <div className="usage-table-wrap">
            <table className="usage-table">
              <thead><tr><th>CLI</th><th>Model</th><th className="num">Lượt</th><th className="num">Vào</th><th className="num">Ra</th><th className="num">Chi phí</th></tr></thead>
              <tbody>
                {rows.map((r) => (
                  <tr key={`${r.cli}:${r.model}`}>
                    <td><span className={`dot c-${r.cli}`} style={{ display: "inline-block", marginRight: 6 }} />{cliLabel(r.cli)}</td>
                    <td>{r.model || <span style={{ color: "var(--text-3)" }}>Lịch sử cũ (chưa ghi model)</span>}</td>
                    <td className="num">{r.runs}</td>
                    <td className="num">{fmtTok(r.input_tokens)}</td>
                    <td className="num">{fmtTok(r.output_tokens)}</td>
                    <td className="num">{fmtUsd(r.cost_micro_usd)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}
