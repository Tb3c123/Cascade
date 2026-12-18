import { useState } from "react";
import { openWithTotp } from "./api";
import { openTerminal, type TermState } from "./store";
import { termVi as t } from "./text";
import { TotpPrompt } from "./TotpPrompt";

/** Nút trên thẻ claude, agy: mở menu đăng nhập trong terminal web bằng một mã TOTP. */
export function TerminalLogin({ term }: { term: TermState }) {
  const [asking, setAsking] = useState(false);
  const v = term.view;
  if (!v || v.locked) return null;
  if (v.active) return <span className="cb-dim">{t.busy}</span>;
  if (!asking) return <button type="button" className="ctl upd-main" onClick={() => setAsking(true)}>{t.openLogin}</button>;
  const submit = async (code: string) => {
    const ticket = await openWithTotp(v, code, "login");
    setAsking(false);
    openTerminal({ ticket, mode: "login" });
  };
  return <TotpPrompt label={t.totpOpen} note={v.enabled ? t.loginNote : t.enableNote} onSubmit={submit} onCancel={() => setAsking(false)} />;
}
