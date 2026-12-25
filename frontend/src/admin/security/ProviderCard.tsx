import { type FormEvent, useState } from "react";
import { googleRedirectUri, googleStartUrl, type LinkedAccount, type OAuthProvider, saveOAuthConfig, unlinkProvider } from "../../api";
import { GithubDevice } from "../../auth/GithubDevice";
import { vi } from "../../shared/vi";
import { ConfirmButton } from "./ConfirmButton";
import { secText } from "./text";
import { useAction } from "./useAction";

interface Props { provider: OAuthProvider; clientId: string | null; hasSecret: boolean; account?: LinkedAccount; reload: () => Promise<void> }

export function ProviderCard({ provider, clientId, hasSecret, account, reload }: Props) {
  const google = provider === "google";
  const [id, setId] = useState(clientId ?? "");
  const [secret, setSecret] = useState("");
  const [device, setDevice] = useState(false);
  const { busy, error, run } = useAction();
  const ready = !!clientId && (!google || hasSecret);
  const save = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => {
      await saveOAuthConfig(provider, id.trim(), google ? secret.trim() : undefined);
      setSecret("");
      await reload();
    });
  };
  const link = () => (google ? window.location.assign(googleStartUrl("link")) : setDevice(true));
  return (
    <div className="sec-provider">
      <div className="sec-row">
        <b className="sec-grow">{google ? "Google (OAuth 2.0)" : "GitHub (Device Flow)"}</b>
        <span className={account ? "ds-pill is-ok" : "ds-pill"}>{account ? secText.linkedAs(account.handle) : secText.notLinked}</span>
      </div>
      <p className="sec-hint">{google ? secText.googleGuide(googleRedirectUri()) : secText.githubGuide}</p>
      <form className="sec-row" onSubmit={save}>
        <input aria-label={`${provider} Client ID`} placeholder="Client ID" value={id} onChange={(e) => setId(e.target.value)} required />
        {google && (
          <input type="password" autoComplete="off" aria-label="Google Client Secret" placeholder={hasSecret ? secText.secretKept : "Client Secret"} value={secret} onChange={(e) => setSecret(e.target.value)} />
        )}
        <button type="submit" className="btn" disabled={busy || !id.trim()}>{vi.app.save}</button>
      </form>
      <div className="sec-row">
        {account ? (
          <ConfirmButton label={secText.unlink} disabled={busy} onConfirm={() => void run(async () => { await unlinkProvider(provider); await reload(); })} />
        ) : (
          <button type="button" className="btn primary" disabled={busy || !ready || device} onClick={link}>{secText.link}</button>
        )}
      </div>
      {device && !account && <GithubDevice mode="link" onDone={() => { setDevice(false); void reload(); }} />}
      {error && <div className="auth-msg err" role="alert">{error}</div>}
    </div>
  );
}
