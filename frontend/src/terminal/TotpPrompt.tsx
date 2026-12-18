import { type FormEvent, useState } from "react";
import { errText, termVi as t } from "./text";

export interface TotpPromptProps {
  label: string;
  note?: string;
  onSubmit: (code: string) => Promise<void>;
  onCancel: () => void;
}

/** Ô nhập mã TOTP 6 số cho các thao tác mở rộng quyền của terminal web. */
export function TotpPrompt(p: TotpPromptProps) {
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError("");
    try {
      await p.onSubmit(code);
    } catch (err) {
      setError(errText(err));
      setCode("");
    } finally {
      setBusy(false);
    }
  };
  return (
    <form className="tm-totp" onSubmit={submit}>
      <label>
        <span>{p.label}</span>
        <input inputMode="numeric" autoComplete="one-time-code" maxLength={6} value={code} autoFocus
          aria-label={p.label} onChange={(e) => setCode(e.target.value.replace(/\D/g, ""))} />
      </label>
      {p.note && <span className="cb-dim">{p.note}</span>}
      <div className="cb-actions">
        <button type="submit" className="ctl upd-main" disabled={busy || code.length !== 6}>{t.confirm}</button>
        <button type="button" className="ctl ghost" onClick={p.onCancel}>{t.cancel}</button>
      </div>
      {error && <span className="cb-warn" role="alert">{error}</span>}
    </form>
  );
}
