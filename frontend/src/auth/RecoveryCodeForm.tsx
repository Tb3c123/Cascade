import { type FormEvent, useState } from "react";
import { resetWithRecoveryCode } from "../api";
import { vi } from "../shared/vi";
import { errorText } from "./errorText";
import { extractRecoveryCode, extractRecoveryCodes } from "./recoveryCode";
import { authText } from "./text";

export function RecoveryCodeForm({ onActive }: { onActive: () => void }) {
  const [code, setCode] = useState("");
  const [choices, setChoices] = useState<string[]>([]);
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const load = async (file: File | undefined) => {
    if (!file) return;
    const text = file.size > 64_000 ? "" : await file.text();
    const first = extractRecoveryCode(text);
    setError(first ? "" : authText.noCodeInFile);
    setChoices(extractRecoveryCodes(text));
    if (first) setCode(first);
  };

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setError("");
    if (password.length < 8) return setError(vi.auth.passwordMin);
    setBusy(true);
    try {
      await resetWithRecoveryCode(code.trim(), password);
      onActive();
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form onSubmit={submit}>
      <label className="field">
        {authText.code}
        <input value={code} onChange={(e) => setCode(e.target.value)} placeholder="XXXX-XXXX-XXXX" autoComplete="off" spellCheck={false} required />
      </label>
      <label className="auth-drop" onDragOver={(e) => e.preventDefault()} onDrop={(e) => { e.preventDefault(); void load(e.dataTransfer.files[0]); }}>
        {authText.drop}
        <input type="file" accept=".txt,text/plain" onChange={(e) => { void load(e.target.files?.[0]); e.target.value = ""; }} />
      </label>
      {choices.length > 1 && (
        <label className="field">
          {authText.pickCode(choices.length)}
          <select value={code} onChange={(e) => setCode(e.target.value)}>
            {choices.map((c) => <option key={c} value={c}>{c}</option>)}
          </select>
        </label>
      )}
      <label className="field">
        {authText.newPassword}
        <input type="password" autoComplete="new-password" value={password} onChange={(e) => setPassword(e.target.value)} required />
      </label>
      <div className={error ? "auth-msg err" : "auth-msg"} role={error ? "alert" : undefined}>{error}</div>
      <button type="submit" className="btn primary" aria-busy={busy} disabled={busy || !code.trim() || !password}>{authText.reset}</button>
    </form>
  );
}
