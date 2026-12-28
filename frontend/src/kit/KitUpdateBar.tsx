import { useState } from "react";
import { ApiError } from "../api/client";
import { setKitAuto, updateKit, type KitStatus } from "./api";
import { formatKitTime, kitStateLabel, kitVi as t } from "./text";

const NEEDS_ATTENTION = new Set(["local_edits", "diverged", "error"]);
const errorText = (e: unknown) => e instanceof ApiError && e.message ? e.message : t.updateFailed;

export function KitUpdateBar({ status, onStatus, onUpdated }: {
  status: KitStatus | null; onStatus: (s: KitStatus) => void; onUpdated?: () => void;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const act = async (job: () => Promise<KitStatus>) => {
    setBusy(true); setError("");
    try { onStatus(await job()); } catch (e) { setError(errorText(e)); }
    finally { setBusy(false); }
  };
  const check = async () => {
    setBusy(true); setError("");
    try {
      const result = await updateKit();
      onStatus(result);
      if (result.updated) onUpdated?.();
    } catch (e) { setError(errorText(e)); }
    finally { setBusy(false); }
  };
  const state = status?.state ?? "checking";
  const warning = status && (status.message || status.sync_error || NEEDS_ATTENTION.has(state));
  return (
    <section className="kit-update" aria-label="Trạng thái cập nhật" aria-busy={busy}>
      <div className="kit-update-main">
        <span className={`ds-pill ${NEEDS_ATTENTION.has(state) ? "is-warn" : state === "ok" ? "is-ok" : ""}`}>
          <span className="ds-dot" />{kitStateLabel[state]}
        </span>
        <span className="kit-update-time">{t.updatedAt}: {formatKitTime(status?.updated_at ?? null)}</span>
        <span className="kit-update-time">{t.checked}: {formatKitTime(status?.checked_at ?? null)}</span>
      </div>
      <div className="kit-update-actions">
        <label className="kit-auto">
          <input type="checkbox" role="switch" checked={status?.auto ?? false} disabled={!status || busy}
            onChange={(e) => void act(() => setKitAuto(e.target.checked))} />
          <span>{t.auto}</span>
        </label>
        <button className="btn primary kit-check" type="button" disabled={!status || busy || state === "checking"}
          aria-busy={busy} onClick={() => void check()}>{busy ? t.loading : t.checkNow}</button>
      </div>
      {warning && <p className="kit-update-warning" role="alert">{status.message || status.sync_error || kitStateLabel[state]}</p>}
      {error && <p className="kit-update-warning" role="alert">{error}</p>}
    </section>
  );
}
