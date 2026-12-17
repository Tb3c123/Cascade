import { useEffect, useRef, useState } from "react";

/** Menu nổi của một hàng sidebar: đặt dưới nút, đóng khi bấm ra ngoài, nhấn Esc hoặc cuộn danh sách. */
export function useRowMenu(width: number, height: number, onOpenChange?: (open: boolean) => void) {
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
    const away = (e: Event) => {
      const node = e.target as Node;
      if (!popRef.current?.contains(node) && !btnRef.current?.contains(node)) setMenu(false);
    };
    const scrolled = (e: Event) => (e.target as Node).contains(btnRef.current) && setMenu(false);
    const esc = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      setMenu(false);
      btnRef.current?.focus();
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("scroll", scrolled, true);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("scroll", scrolled, true);
      document.removeEventListener("keydown", esc);
    };
  });

  const toggle = () => {
    if (!open && btnRef.current) {
      const r = btnRef.current.getBoundingClientRect();
      setPos({
        top: Math.min(r.bottom + 4, window.innerHeight - height - 8),
        left: Math.max(8, Math.min(r.right - width, window.innerWidth - width - 8)),
      });
    }
    setMenu(!open);
  };
  /** Đóng menu rồi chạy hành động của mục được chọn. */
  const pick = (action: () => void) => () => {
    setMenu(false);
    action();
  };

  return { open, pos, btnRef, popRef, toggle, pick };
}
