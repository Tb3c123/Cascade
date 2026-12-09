import { type ReactNode, useEffect, useRef } from "react";
import { IconX } from "./icons";
import { vi } from "./vi";

interface ModalProps {
  id?: string;
  title: string;
  titleId?: string;
  closable?: boolean;
  wide?: boolean;
  onClose?: () => void;
  children: ReactNode;
}

const FOCUSABLE =
  'button:not([disabled]), input:not([disabled]), select, textarea, [href], [tabindex]:not([tabindex="-1"])';

export function Modal({ id, title, titleId = "modal-title", closable = true, wide, onClose, children }: ModalProps) {
  const ref = useRef<HTMLDivElement>(null);
  const canClose = closable !== false;

  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    ref.current?.querySelector<HTMLElement>("input, button")?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && canClose) {
        e.stopPropagation();
        onClose?.();
      } else if (e.key === "Tab" && ref.current) {
        // Focus trap trong modal (DESIGN.md §4.7).
        const items = Array.from(ref.current.querySelectorAll<HTMLElement>(FOCUSABLE));
        if (items.length === 0) return;
        const first = items[0];
        const last = items[items.length - 1];
        if (e.shiftKey && document.activeElement === first) {
          e.preventDefault();
          last.focus();
        } else if (!e.shiftKey && document.activeElement === last) {
          e.preventDefault();
          first.focus();
        }
      }
    };
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      prev?.focus?.();
    };
  }, [canClose, onClose]);

  return (
    <div
      className="modal-backdrop"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && canClose) onClose?.();
      }}
    >
      <div
        ref={ref}
        id={id}
        className={wide ? "modal modal-wide" : "modal"}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
      >
        {canClose && (
          <button type="button" className="btn icon ghost modal-x" aria-label={vi.app.close} onClick={onClose}>
            <IconX />
          </button>
        )}
        <h2 id={titleId}>{title}</h2>
        {children}
      </div>
    </div>
  );
}
