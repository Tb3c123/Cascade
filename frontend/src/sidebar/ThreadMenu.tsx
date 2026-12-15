import { useEffect, useRef, useState } from "react";
import { IconEdit, IconTrash } from "../shared/icons";
import { vi } from "../shared/vi";

interface ThreadMenuProps {
  pinned?: boolean;
  isRunning: boolean;
  onTogglePin?: () => void;
  onRename: () => void;
  onDelete: () => void;
  onOpenChange?: (open: boolean) => void;
}

export function ThreadMenu({ pinned, isRunning, onTogglePin, onRename, onDelete, onOpenChange }: ThreadMenuProps) {
  const [open, setOpen] = useState(false);
  const [pos, setPos] = useState({ top: 0, left: 0 });
  const btnRef = useRef<HTMLButtonElement>(null);
  const popRef = useRef<HTMLDivElement>(null);

  const setMenu = (next: boolean) => {
    setOpen(next);
    onOpenChange?.(next);
  };

  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      const node = e.target as Node;
      if (!popRef.current?.contains(node) && !btnRef.current?.contains(node)) setMenu(false);
    };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setMenu(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  });

  const toggle = () => {
    if (!open && btnRef.current) {
      const r = btnRef.current.getBoundingClientRect();
      setPos({
        top: Math.min(r.bottom + 4, window.innerHeight - 130),
        left: Math.max(8, Math.min(r.right - 148, window.innerWidth - 156)),
      });
    }
    setMenu(!open);
  };

  return (
    <>
      <button
        ref={btnRef}
        type="button"
        className="btn icon ghost thread-more"
        aria-label={vi.sidebar.openMenu}
        aria-expanded={open}
        aria-haspopup="menu"
        onClick={(e) => {
          e.stopPropagation();
          toggle();
        }}
      >
        ⋮
      </button>
      {open && (
        <div ref={popRef} className="popover thread-menu" role="menu" style={{ top: pos.top, left: pos.left }}>
          {onTogglePin && (
            <button
              type="button"
              role="menuitem"
              className={`thread${pinned ? " pin-active" : ""}`}
              onClick={() => {
                setMenu(false);
                onTogglePin();
              }}
            >
              <span>{pinned ? "★" : "☆"}</span>
              <span>{pinned ? vi.sidebar.unpinThread : vi.sidebar.pinThread}</span>
            </button>
          )}
          <button
            type="button"
            role="menuitem"
            className="thread"
            onClick={() => {
              setMenu(false);
              onRename();
            }}
          >
            <IconEdit />
            <span>{vi.app.rename}</span>
          </button>
          <button
            type="button"
            role="menuitem"
            className="thread danger-txt"
            disabled={isRunning}
            onClick={() => {
              setMenu(false);
              onDelete();
            }}
          >
            <IconTrash />
            <span>{vi.app.delete}</span>
          </button>
        </div>
      )}
    </>
  );
}
