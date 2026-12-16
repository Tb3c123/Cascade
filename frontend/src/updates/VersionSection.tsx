import { useState } from "react";
import type { CliUpdateInfo } from "../api/updates";
import { updatesVi as t } from "./text";
import type { CliAction, CliJob } from "./useCliJobs";

export interface VersionSectionProps {
  info?: CliUpdateInfo;
  job?: CliJob;
  onAct: (action: CliAction) => unknown;
}

export function VersionSection({ info, job, onAct }: VersionSectionProps) {
  const [confirming, setConfirming] = useState(false);
  const busy = !!job?.running;
  const act = (action: CliAction) => {
    setConfirming(false);
    void onAct(action);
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
          <button type="button" className="ctl upd-main" aria-busy={job?.running === "update"} disabled={busy} onClick={() => (confirming ? act("update") : setConfirming(true))}>
            {confirming ? t.confirm : t.update}
          </button>
        )}
        {info?.can_rollback && <button type="button" className="ctl" aria-busy={job?.running === "rollback"} disabled={busy} onClick={() => act("rollback")}>{t.rollback}</button>}
        <button type="button" className="ctl" aria-busy={job?.running === "check"} disabled={busy} onClick={() => act("check")}>{t.check}</button>
      </div>
      {job?.message && <small aria-live="polite">{job.message}</small>}
    </div>
  );
}
