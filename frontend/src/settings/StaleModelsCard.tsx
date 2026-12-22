import type { ModelCatalog, OrchestratorSettings } from "../api";
import { cliLabel } from "../shared/format";
import { vi } from "../shared/vi";
import { type StaleModel, findStale } from "./staleModels";

const vnClock = (unix: number) =>
  new Date(unix * 1000).toLocaleTimeString("vi-VN", { hour: "2-digit", minute: "2-digit", timeZone: "Asia/Ho_Chi_Minh" });

interface Props { draft: OrchestratorSettings; models: ModelCatalog; onChange: (next: OrchestratorSettings) => void }

/** Giờ quét gần nhất + các tầng trỏ vào model đã bị bỏ; chỉ sửa nháp khi bấm Áp dụng (vẫn cần Lưu). */
export function StaleModelsCard({ draft, models, onChange }: Props) {
  const stale = findStale(draft, models);
  const apply = (items: StaleModel[]) => {
    const tier_map = structuredClone(draft.tier_map);
    for (const s of items) {
      const t = tier_map[s.tier]?.[s.cli];
      if (t && s.suggest) t.model = s.suggest;
    }
    onChange({ ...draft, tier_map });
  };
  const s = vi.settings.staleModels;
  return (
    <section className={`settings-card stale-card${stale.length ? " has-stale" : ""}`} aria-live="polite">
      <div className="usage-head">
        <span className="stale-meta">
          {models.fetched_at ? s.scanned(vnClock(models.fetched_at)) : s.notScanned} · agy {models.agy.length} · claude {models.claude.length} · codex {models.codex.length}
        </span>
        {stale.length > 1 && <button type="button" className="btn ghost" onClick={() => apply(stale)}>{s.applyAll}</button>}
      </div>
      {stale.length === 0 ? <p className="stale-ok">{s.allGood}</p> : stale.map((x) => (
        <div key={`${x.tier}:${x.cli}`} className="stale-row">
          <span>{vi.tierNames[x.tier as keyof typeof vi.tierNames] ?? x.tier} · {cliLabel(x.cli)} · <s>{x.model}</s></span>
          <span className="stale-pill">{x.suggest ? s.replaced(x.suggest) : s.removed}</span>
          {x.suggest && <button type="button" className="btn ghost" onClick={() => apply([x])}>{s.apply}</button>}
        </div>
      ))}
    </section>
  );
}
