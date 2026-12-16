import { useState } from "react";
import type { CliName } from "../api/types";
import { type CliUpdateInfo, runUpdate } from "../api/updates";
import { updatesVi as t } from "./text";

export interface VersionSectionProps {
  cli: CliName;
  info?: CliUpdateInfo;
  onRefresh: (force?: boolean) => Promise<void>;
}

export function VersionSection({ cli, info, onRefresh }: VersionSectionProps) {
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");

  const act = async (action: "update" | "rollback") => {
    setBusy(true);
    setConfirming(false);
    setMessage(t.working);
    try {
      const r = await runUpdate(cli, action);
      setMessage(t.done(r.version ?? "?"));
      await onRefresh();
    } catch (err) {
      setMessage(err instanceof Error && err.message ? err.message : t.failed);
    } finally {
      setBusy(false);
    }
  };

  const versions = [...new Set(Object.values(info?.installed ?? {}).filter((v): v is string => !!v))];
  return (
    <div className="pop-row upd">
      <span>{t.version}</span>
      <b className="num">{versions.join(" / ") || "—"}</b>
      <small>
        {!info?.latest ? t.unknown : info.update_available ? t.latest(info.latest) : t.upToDate}
        {versions.length > 1 && ` · ${t.mixed}`}
      </small>
      <div className="upd-actions">
        {info?.update_available && (
          <button type="button" className="ctl upd-main" disabled={busy} onClick={() => (confirming ? act("update") : setConfirming(true))}>
            {confirming ? t.confirm : t.update}
          </button>
        )}
        {info?.can_rollback && <button type="button" className="ctl" disabled={busy} onClick={() => act("rollback")}>{t.rollback}</button>}
        <button type="button" className="ctl" disabled={busy} onClick={() => onRefresh(true)}>{t.check}</button>
      </div>
      {message && <small aria-live="polite">{message}</small>}
    </div>
  );
}
