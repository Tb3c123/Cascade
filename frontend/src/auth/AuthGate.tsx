import { type FormEvent, useCallback, useEffect, useState } from "react";
import { ApiError, getMe, loginAuth, setOnUnauthorized, setupAuth } from "../api";
import { Modal } from "../shared/Modal";
import { vi } from "../shared/vi";
import { TotpStep } from "./TotpStep";

type Phase = "loading" | "setup" | "login" | "totp" | "active";

function errorText(e: unknown): string {
  if (e instanceof ApiError) {
    if (e.status === 0) return vi.errors.network;
    if (e.status === 429) return vi.auth.tooMany(e.retryAfter ?? 30);
    if (e.message) return e.message;
  }
  return vi.errors.generic;
}

export function AuthGate({ onAuthenticated }: { onAuthenticated: () => void }) {
  const [phase, setPhase] = useState<Phase>("loading");
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [uri, setUri] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      const me = await getMe();
      if (me.stage === "active") setPhase("active");
      else if (me.stage === "totp") setPhase("totp");
      else setPhase(me.setup_required ? "setup" : "login");
    } catch (e) {
      setError(errorText(e));
      setPhase("login");
    }
  }, []);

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

  if (phase === "active" || phase === "loading") return null;
  const isSetup = phase === "setup";
  const title = phase === "totp" ? vi.auth.totpTitle : isSetup ? vi.auth.setupTitle : vi.auth.loginTitle;

  return (
    <Modal id="auth-modal" title={title} closable={false}>
      {phase === "totp" ? (
        <TotpStep otpauthUri={uri} onVerified={() => setPhase("active")} />
      ) : (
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
      )}
    </Modal>
  );
}
