import { useEffect, useState } from "react";
import { ApiError, verifyTotp } from "../api";
import { vi } from "../shared/vi";
import { OtpInput } from "./OtpInput";
import { QrPreview } from "./QrPreview";

const secondsLeft = () => 30 - (Math.floor(Date.now() / 1000) % 30);

interface TotpStepProps {
  otpauthUri?: string | null;
  onVerified: () => void;
}

export function TotpStep({ otpauthUri, onVerified }: TotpStepProps) {
  const [left, setLeft] = useState(secondsLeft);
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [resetKey, setResetKey] = useState(0);

  useEffect(() => {
    const t = window.setInterval(() => setLeft(secondsLeft()), 1000);
    return () => window.clearInterval(t);
  }, []);

  const submit = async (value: string) => {
    if (busy || value.length !== 6) return;
    setBusy(true);
    setError("");
    try {
      const r = await verifyTotp(value);
      if (r.stage === "active") onVerified();
    } catch (e) {
      if (e instanceof ApiError && e.status === 429) setError(vi.auth.tooMany(e.retryAfter ?? 30));
      else if (e instanceof ApiError && e.status === 0) setError(vi.errors.network);
      else setError(vi.auth.codeWrong);
      setCode("");
      setResetKey((k) => k + 1);
    } finally {
      setBusy(false);
    }
  };

  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        void submit(code);
      }}
    >
      <p>{otpauthUri ? vi.auth.totpSetupDesc : vi.auth.totpDesc}</p>
      {otpauthUri && <QrPreview otpauthUri={otpauthUri} />}
      <OtpInput
        onComplete={(c) => void submit(c)}
        onChange={setCode}
        disabled={busy}
        error={error !== ""}
        resetKey={resetKey}
      />
      <div className={error ? "auth-msg err" : "auth-msg"} role={error ? "alert" : undefined}>
        {error || <span className="num">{vi.auth.countdown(left)}</span>}
      </div>
      <button type="submit" className="btn primary" aria-busy={busy} disabled={busy || code.length !== 6}>
        {busy ? vi.auth.verifying : vi.auth.verify}
      </button>
    </form>
  );
}
