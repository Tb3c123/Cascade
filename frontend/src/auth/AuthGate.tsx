import { type FormEvent, useCallback, useEffect, useState } from "react";
import { type AuthMe, getMe, loginAuth, passkeySupported, setOnUnauthorized, setupAuth } from "../api";
import { Modal } from "../shared/Modal";
import { vi } from "../shared/vi";
import { errorText } from "./errorText";
import { OAuthLogin } from "./OAuthLogin";
import { clearOAuthResult, readOAuthResult } from "./oauthResult";
import { PasskeyLogin } from "./PasskeyLogin";
import { RecoveryPanel } from "./RecoveryPanel";
import { authText } from "./text";
import { TotpStep } from "./TotpStep";
import "./auth.css";

type Phase = "loading" | "setup" | "login" | "totp" | "active";

export function AuthGate({ onAuthenticated }: { onAuthenticated: () => void }) {
  const [phase, setPhase] = useState<Phase>("loading");
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [uri, setUri] = useState<string | null>(null);
  const [me, setMe] = useState<AuthMe | null>(null);
  const [recovering, setRecovering] = useState(false);
  const [notice, setNotice] = useState(() => readOAuthResult(window.location.search));

  const refresh = useCallback(async () => {
    try {
      const me = await getMe();
      setMe(me);
      if (me.stage === "active") setPhase("active");
      else if (me.stage === "totp") setPhase("totp");
      else setPhase(me.setup_required ? "setup" : "login");
    } catch (e) {
      setError(errorText(e));
      setPhase("login");
    }
  }, []);

  useEffect(clearOAuthResult, []);

  useEffect(() => {
    void refresh();
    setOnUnauthorized(() => {
      setPassword("");
      setUri(null);
      void refresh();
    });
    return () => setOnUnauthorized(null);
  }, [refresh]);

  useEffect(() => {
    if (phase === "active") onAuthenticated();
  }, [phase, onAuthenticated]);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setError("");
    if (password.length < 8 && phase === "setup") return setError(vi.auth.passwordMin);
    if (phase === "setup" && password !== confirm) return setError(vi.auth.passwordMismatch);
    setBusy(true);
    try {
      const r = phase === "setup" ? await setupAuth(password) : await loginAuth(password);
      setUri(r.otpauth_uri ?? null);
      setPassword("");
      setConfirm("");
      setPhase(r.stage === "active" ? "active" : "totp");
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  };

  const activate = () => { setRecovering(false); setNotice(null); setPhase("active"); };
  if (phase === "loading") return null;
  if (phase === "active") {
    return notice && (
      <Modal title="Google" onClose={() => setNotice(null)}>
        <div className={notice.ok ? "auth-msg ok" : "auth-msg err"} role="status">{notice.text}</div>
      </Modal>
    );
  }
  const isSetup = phase === "setup";
  const title = recovering ? authText.recoverTitle : phase === "totp" ? vi.auth.totpTitle : isSetup ? vi.auth.setupTitle : vi.auth.loginTitle;

  return (
    <Modal id="auth-modal" title={title} closable={false}>
      {recovering ? (
        <RecoveryPanel me={me} onActive={activate} onBack={() => setRecovering(false)} />
      ) : phase === "totp" ? (
        <TotpStep otpauthUri={uri} onVerified={activate} />
      ) : (
        <>
        {phase === "login" && !!me?.passkey_count && passkeySupported() && (
          <PasskeyLogin onActive={activate} />
        )}
        {notice && !notice.ok && <div className="auth-msg err" role="alert">{notice.text}</div>}
        <form onSubmit={submit}>
          <p>{isSetup ? vi.auth.setupDesc : vi.auth.loginDesc}</p>
          <label className="field">
            {vi.auth.password}
            <input
              type="password"
              autoComplete={isSetup ? "new-password" : "current-password"}
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              required
            />
          </label>
          {isSetup && (
            <label className="field">
              {vi.auth.confirmPassword}
              <input
                type="password"
                autoComplete="new-password"
                value={confirm}
                onChange={(e) => setConfirm(e.target.value)}
                required
              />
            </label>
          )}
          <div className={error ? "auth-msg err" : "auth-msg"} role={error ? "alert" : undefined}>
            {error}
          </div>
          <button type="submit" className="btn primary" aria-busy={busy} disabled={busy || password === ""}>
            {vi.auth.continue}
          </button>
        </form>
        {phase === "login" && me && <OAuthLogin me={me} onActive={activate} />}
        </>
      )}
      {!recovering && !isSetup && (
        <button type="button" className="auth-link" onClick={() => { setError(""); setRecovering(true); }}>{authText.forgot}</button>
      )}
    </Modal>
  );
}
