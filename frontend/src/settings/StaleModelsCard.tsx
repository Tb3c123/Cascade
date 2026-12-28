import { useState } from "react";
import type { ModelCatalog, OrchestratorSettings } from "../api";
import { cliLabel } from "../shared/format";
import { vi } from "../shared/vi";
import { type StaleModel, findStale } from "./staleModels";

const vnClock = (unix: number) =>
  new Date(unix * 1000).toLocaleTimeString("vi-VN", { hour: "2-digit", minute: "2-digit", timeZone: "Asia/Ho_Chi_Minh" });

interface Props {
  draft: OrchestratorSettings;
  models: ModelCatalog;
  onChange: (next: OrchestratorSettings) => void;
  onApplySave?: (next: OrchestratorSettings) => Promise<void>;
}

/** Giờ quét gần nhất + các tầng trỏ vào model đã bị bỏ; bấm Áp dụng tự lưu ngay (nếu có onApplySave). */
export function StaleModelsCard({ draft, models, onChange, onApplySave }: Props) {
  const [busy, setBusy] = useState(false);
  const [savedMsg, setSavedMsg] = useState("");
  const stale = findStale(draft, models);
  const apply = async (items: StaleModel[]) => {
    const tier_map = structuredClone(draft.tier_map);
    for (const s of items) {
      const t = tier_map[s.tier]?.[s.cli];
      if (t && s.suggest) t.model = s.suggest;
    }
    const next = { ...draft, tier_map };
    if (!onApplySave) {
      onChange(next);
      return;
    }
    setBusy(true);
    setSavedMsg("");
    try {
      await onApplySave(next);
      setSavedMsg("Đã áp dụng & lưu.");
    } catch {
      onChange(next);
      setSavedMsg("Đã áp dụng vào nháp, chưa lưu được — bấm Lưu để thử lại.");
    } finally {
      setBusy(false);
    }
  };
  const s = vi.settings.staleModels;
  return (
    <section className={`settings-card stale-card${stale.length ? " has-stale" : ""}`} aria-live="polite" aria-busy={busy}>
      <div className="usage-head">
        <span className="stale-meta">
          {models.fetched_at ? s.scanned(vnClock(models.fetched_at)) : s.notScanned} · agy {models.agy.length} · claude {models.claude.length} · codex {models.codex.length}
        </span>
        {stale.length > 1 && <button type="button" className="btn ghost" disabled={busy} onClick={() => void apply(stale)}>{busy ? "Đang lưu…" : s.applyAll}</button>}
      </div>
      {savedMsg && <p className={savedMsg.includes("chưa lưu") ? "cb-warn" : "stale-ok"} role="status">{savedMsg}</p>}
      {stale.length === 0 ? (!savedMsg && <p className="stale-ok">{s.allGood}</p>) : stale.map((x) => (
        <div key={`${x.tier}:${x.cli}`} className="stale-row">
          <span>{vi.tierNames[x.tier as keyof typeof vi.tierNames] ?? x.tier} · {cliLabel(x.cli)} · <s>{x.model}</s></span>
          <span className="stale-pill">{x.suggest ? s.replaced(x.suggest) : s.removed}</span>
          {x.suggest && <button type="button" className="btn ghost" disabled={busy} onClick={() => void apply([x])}>{s.apply}</button>}
        </div>
      ))}
    </section>
  );
}
