import { useState } from "react";
import { regenerateRecoveryCodes } from "../../api";
import { RECOVERY_FILE, recoveryFileText } from "../../auth/recoveryCode";
import { vi } from "../../shared/vi";
import { ConfirmButton } from "./ConfirmButton";
import { secText } from "./text";
import { useAction } from "./useAction";

function download(codes: string[]) {
  const url = URL.createObjectURL(new Blob([recoveryFileText(codes)], { type: "text/plain;charset=utf-8" }));
  const a = document.createElement("a");
  a.href = url;
  a.download = RECOVERY_FILE;
  a.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export function RecoverySection({ left, reload }: { left: number; reload: () => Promise<void> }) {
  const [codes, setCodes] = useState<string[]>([]);
  const [copy, setCopy] = useState("");
  const { busy, error, run } = useAction();
  const create = () => void run(async () => {
    setCodes((await regenerateRecoveryCodes()).codes);
    setCopy("");
    await reload();
  });
  // Trang http không có clipboard: báo để người dùng tải tệp thay vì im lặng.
  const copyAll = () => {
    const job = navigator.clipboard?.writeText(codes.join("\n"));
    if (!job) return setCopy(secText.copyFailed);
    job.then(() => setCopy(vi.app.copied), () => setCopy(secText.copyFailed));
  };
  return (
    <section className="ds-card">
      <div className="ds-card-head">
        <h3>{secText.recovery}</h3>
        <span className={left > 2 ? "ds-pill is-ok" : "ds-pill is-warn"}>{secText.left(left)}</span>
      </div>
      <p className="sec-hint">{secText.recoveryHint}</p>
      <div className="sec-row">
        {left > 0 ? (
          <ConfirmButton label={secText.regenerate} disabled={busy} onConfirm={create} />
        ) : (
          <button type="button" className="btn primary" disabled={busy} onClick={create}>{secText.regenerate}</button>
        )}
      </div>
      {codes.length > 0 && (
        <>
          <p className="sec-hint">{secText.once}</p>
          <ul className="sec-codes">{codes.map((c) => <li key={c}>{c}</li>)}</ul>
          <div className="sec-row">
            <button type="button" className="btn primary" onClick={() => download(codes)}>{secText.download}</button>
            <button type="button" className="btn" onClick={copyAll}>{secText.copyAll}</button>
            <span className="sec-hint" role="status">{copy}</span>
          </div>
        </>
      )}
      {error && <div className="auth-msg err" role="alert">{error}</div>}
    </section>
  );
}
