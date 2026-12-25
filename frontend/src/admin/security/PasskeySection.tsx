import { useState } from "react";
import { deletePasskey, type PasskeyItem, passkeyRegister, passkeySupported } from "../../api";
import { vi } from "../../shared/vi";
import { ConfirmButton } from "./ConfirmButton";
import { secText } from "./text";
import { useAction } from "./useAction";

const day = (ts: number) => new Date(ts * 1000).toLocaleDateString("vi-VN", { timeZone: "Asia/Ho_Chi_Minh" });

export function PasskeySection({ items, reload }: { items: PasskeyItem[]; reload: () => Promise<void> }) {
  const [label, setLabel] = useState("");
  const { busy, error, run } = useAction();
  const add = () => run(async () => {
    await passkeyRegister(label.trim(), items.map((p) => p.cred_id));
    setLabel("");
    await reload();
  });
  return (
    <section className="ds-card">
      <div className="ds-card-head"><h3>{secText.passkeys}</h3></div>
      {items.length === 0 && <p className="sec-hint">{secText.noPasskey}</p>}
      <ul className="sec-list">
        {items.map((p) => (
          <li key={p.cred_id}>
            <span className="sec-grow"><b>{p.label}</b><small>{secText.used(day(p.created_at), p.last_used_at ? day(p.last_used_at) : null)}</small></span>
            <ConfirmButton label={vi.app.delete} disabled={busy} onConfirm={() => void run(async () => { await deletePasskey(p.cred_id); await reload(); })} />
          </li>
        ))}
      </ul>
      {passkeySupported() ? (
        <div className="sec-row">
          <input aria-label={secText.deviceName} placeholder={secText.deviceName} maxLength={60} value={label} onChange={(e) => setLabel(e.target.value)} />
          <button type="button" className="btn primary" disabled={busy} aria-busy={busy} onClick={() => void add()}>{secText.addPasskey}</button>
        </div>
      ) : (
        <p className="sec-hint">{secText.unsupported}</p>
      )}
      {error && <div className="auth-msg err" role="alert">{error}</div>}
    </section>
  );
}
