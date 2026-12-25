import { useState } from "react";
import { passkeyLogin } from "../api";
import { errorText } from "./errorText";
import { authText } from "./text";

export function PasskeyLogin({ onActive }: { onActive: () => void }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const login = async () => {
    setError("");
    setBusy(true);
    try {
      await passkeyLogin();
      onActive();
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="auth-stack">
      <button type="button" className="btn primary" aria-busy={busy} disabled={busy} onClick={() => void login()}>
        {busy ? authText.passkeyBusy : authText.passkey}
      </button>
      {error && <div className="auth-msg err" role="alert">{error}</div>}
      <span className="auth-hint">{authText.or}</span>
    </div>
  );
}
