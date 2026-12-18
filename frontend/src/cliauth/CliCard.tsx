import type { CliName, CliQuotaView } from "../api";
import type { TermState } from "../terminal/store";
import { TerminalLogin } from "../terminal/TerminalLogin";
import type { CliUpdateInfo } from "../api/updates";
import { cliLabel } from "../shared/format";
import { QuotaDetails } from "../topbar/QuotaDetails";
import type { CliAction, CliJob } from "../updates/useCliJobs";
import { VersionSection } from "../updates/VersionSection";
import type { AuthState } from "./api";
import { ApiKey } from "./ApiKey";
import { CodexLogin } from "./CodexLogin";
import { TerminalHint } from "./TerminalHint";
import { authVi as t } from "./text";

export interface CliCardProps {
  cli: CliName;
  focused: boolean;
  quota?: CliQuotaView;
  auth?: AuthState;
  update?: CliUpdateInfo;
  job?: CliJob;
  onAct: (action: CliAction) => unknown;
  onAuthChanged: () => void;
  term: TermState;
}

function authLabel(a?: AuthState) {
  if (!a || a.logged_in === null) return { cls: "unk", text: t.unknown };
  if (!a.logged_in) return { cls: "off", text: t.off };
  const extra = a.method === "api_key" ? t.apiKey : a.plan ? t.plan(a.plan) : "";
  return { cls: "on", text: extra ? `${t.on} · ${extra}` : t.on };
}

export function CliCard(p: CliCardProps) {
  const a = authLabel(p.auth);
  const loggedIn = p.auth?.logged_in === true;
  return (
    <article className={`cb-card${p.focused ? " focused" : ""}`} aria-label={cliLabel(p.cli)}>
      <div className="cb-id">
        <span className={`cb-av c-${p.cli}`}>{p.cli === "codex" ? "X" : p.cli[0].toUpperCase()}</span>
        <b>{cliLabel(p.cli)}</b>
      </div>
      <span className={`cb-auth ${a.cls}`} title={p.auth?.error ?? undefined}><i />{a.text}</span>
      {p.quota && <QuotaDetails quota={p.quota} />}
      <VersionSection info={p.update} job={p.job} onAct={p.onAct} />
      <div className="cb-foot">
        {p.cli === "codex" ? <CodexLogin loggedIn={loggedIn} onChanged={p.onAuthChanged} /> : <TerminalHint cli={p.cli} loggedIn={loggedIn}><TerminalLogin term={p.term} /></TerminalHint>}
        {p.cli !== "agy" && <ApiKey cli={p.cli} loggedIn={loggedIn} onChanged={p.onAuthChanged} />}
        {p.auth?.logged_in === false && <span className="cb-dim">{t.autoSkip(cliLabel(p.cli))}</span>}
      </div>
    </article>
  );
}
