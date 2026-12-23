import { useState } from "react";
import { IconX } from "./icons";
import { vi } from "./vi";

/** Cảnh báo thiếu bwrap cho codex; đã đóng thì nhớ trên máy này. */
export function BwrapBanner({ needed }: { needed: boolean }) {
  const [hidden, setHidden] = useState(() => { try { return localStorage.getItem("cascade_hide_bwrap") === "1"; } catch { return false; } });
  if (hidden || !needed) return null;
  return (
    <div aria-live="polite" className="guard-banner warn">
      <span>{vi.errors.bwrap}</span>
      <button type="button" className="btn icon ghost" aria-label={vi.app.close} onClick={() => { setHidden(true); try { localStorage.setItem("cascade_hide_bwrap", "1"); } catch { /* ignore */ } }}><IconX /></button>
    </div>
  );
}

export function ErrorToast({ message, onRetry, onClose }: { message: string; onRetry?: () => void; onClose: () => void }) {
  if (!message) return null;
  return (
    <div role="alert" className="toast-err">
      <span style={{ flex: 1 }}>{message}</span>
      {onRetry && <button type="button" className="btn ghost" onClick={onRetry}>{vi.app.retry}</button>}
      <button type="button" className="btn icon ghost" aria-label={vi.app.close} onClick={onClose}><IconX /></button>
    </div>
  );
}
