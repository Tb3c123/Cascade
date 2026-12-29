import { useEffect, useId, useRef, useState } from "react";
import { ContextInspector, type ContextInspectorProps } from "./ContextInspector";
import { CLI_TITLE, ctxLevel, usedPct } from "./model";
import { ctxText } from "./text";
import { useContextDetail } from "./useContextDetail";
import "./detail.css";

export type ContextButtonProps = Omit<ContextInspectorProps, "id" | "ctx" | "onClose"> & {
  /** Đổi khi số liệu cũ: hết lượt, nén xong, đổi model. */
  version: string;
};

/** Nút ở đáy ô soạn: % ngữ cảnh của CLI đang dùng, bấm mở bảng 3 CLI. */
export function ContextButton({ version, ...p }: ContextButtonProps) {
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const id = useId();
  const ctx = useContextDetail(p.threadId, version, open);
  const current = ctx.data?.clis.find((c) => c.cli === p.activeCli);
  const pct = current ? usedPct(current.used, current.window) : null;

  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => { if (!wrap.current?.contains(e.target as Node)) setOpen(false); };
    const esc = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      setOpen(false);
      button.current?.focus();
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", away); document.removeEventListener("keydown", esc); };
  }, [open]);

  return (
    <div className="ctxi-wrap" ref={wrap}>
      <button ref={button} type="button" className={`ctl ctxi-chip c-${p.activeCli} ${ctxLevel(current)}`} aria-haspopup="dialog"
        aria-expanded={open} aria-controls={open ? id : undefined} title={`${CLI_TITLE[p.activeCli]} · ${ctxText.chipTip}`} onClick={() => setOpen((o) => !o)}>
        <span className="dot" aria-hidden="true" />
        <span className={pct === null ? undefined : "ctxi-chip-label"}>{ctxText.chip}</span>
        {pct !== null && <span className="ctxi-chip-pct">{pct}%</span>}
      </button>
      {open && <>
        <div className="ctxi-scrim" aria-hidden="true" onClick={() => setOpen(false)} />
        <ContextInspector {...p} id={id} ctx={ctx} onClose={() => setOpen(false)} />
      </>}
    </div>
  );
}
