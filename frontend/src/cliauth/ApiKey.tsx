import { type FormEvent, useEffect, useState } from "react";
import { deleteClaudeKey, getKeys, type KeysView, setClaudeKey, setCodexKey } from "./api";
import { authVi as t } from "./text";

const errText = (e: unknown) => (e instanceof Error && e.message ? e.message : t.failed);

/** API key cho claude (Cascade giữ, mã hóa) và codex (đưa một lần cho codex tự giữ). */
export function ApiKey({ cli, loggedIn, onChanged }: { cli: "claude" | "codex"; loggedIn: boolean; onChanged: () => void }) {
  const [keys, setKeys] = useState<KeysView | null>(null);
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [done, setDone] = useState(false);
  useEffect(() => { if (cli === "claude") getKeys().then(setKeys, () => undefined); }, [cli]);

  const run = async (fn: () => Promise<void>) => {
    setBusy(true);
    setError("");
    try { await fn(); setKey(""); setDone(true); onChanged(); } catch (e) { setError(errText(e)); } finally { setBusy(false); }
  };
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (cli === "codex" && loggedIn && !window.confirm(t.keyCodexConfirm)) return;
    void run(async () => {
      if (cli === "claude") setKeys(await setClaudeKey(key));
      else await setCodexKey(key, loggedIn);
    });
  };
  const saved = cli === "claude" && keys?.claude.set;
  return (
    <details className="cb-more">
      <summary>{saved ? t.keyInUse(keys?.claude.hint ?? "") : t.keyUse}</summary>
      <div className="cb-term">
        <span className="cb-dim">{cli === "claude" ? t.keyClaudeNote : t.keyCodexNote}</span>
        {saved && (
          <button type="button" className="ctl ghost" disabled={busy}
            onClick={() => run(async () => setKeys(await deleteClaudeKey()))}>{t.keyRemove}</button>
        )}
        <form className="cb-key" onSubmit={submit}>
          <input type="password" autoComplete="off" spellCheck={false} value={key} aria-label={t.keyLabel(cli)}
            placeholder={cli === "claude" ? "sk-ant-…" : "sk-…"} onChange={(e) => { setKey(e.target.value); setDone(false); }} />
          <button type="submit" className="ctl upd-main" disabled={busy || key.trim().length < 20}>{saved ? t.keyReplace : t.keySave}</button>
        </form>
        {done && !error && <span className="cb-ok" role="status">{t.keySaved}</span>}
        {error && <span className="cb-warn" role="alert">{error}</span>}
      </div>
    </details>
  );
}
