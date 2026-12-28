import { type FormEvent, type ReactNode, useEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { pluginVi as t } from "./text";

/** Vỏ hộp thoại dùng chung: portal, Esc chỉ đóng hộp này, giữ tiêu điểm bên trong. */
export function PluginModal({ title, onClose, onSubmit, foot, children }: {
  title: string; onClose: () => void; onSubmit: () => void; foot: ReactNode; children: ReactNode;
}) {
  const box = useRef<HTMLFormElement>(null);
  // Nút đang giữ tiêu điểm bị khóa hoặc gỡ (đổi bước, đang gửi) thì kéo về hộp để Esc không lọt ra ngoài.
  useEffect(() => { if (!box.current?.contains(document.activeElement)) box.current?.focus(); });
  const submit = (e: FormEvent) => { e.preventDefault(); onSubmit(); };
  return createPortal(
    <div className="plg-overlay" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <form ref={box} tabIndex={-1} className="plg-modal" role="dialog" aria-modal="true" aria-label={title} onSubmit={submit}
        onKeyDown={(e) => { if (e.key !== "Escape") return; e.stopPropagation(); onClose(); }}>
        <header className="plg-modal-head">
          <h3>{title}</h3>
          <button type="button" className="btn ghost plg-btn" aria-label={t.close} onClick={onClose}>✕</button>
        </header>
        <div className="plg-modal-body">{children}</div>
        <footer className="plg-modal-foot">{foot}</footer>
      </form>
    </div>,
    document.body,
  );
}
