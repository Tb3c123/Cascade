import { useEffect, useRef, useState } from "react";
import type { NotificationItem } from "../api/notifications";
import { vnClock } from "../teams/roomEvents";
import { groupNotifications } from "./notificationModel";
import type { useNotifications } from "./useNotifications";
import "./notifications.css";

const KIND: Record<NotificationItem["kind"], string> = { message: "Tin mới", ping: "@ping", reply: "Trả lời", run_done: "AI xong", run_failed: "AI lỗi" };

interface Props {
  notes: ReturnType<typeof useNotifications>;
  onOpen: (n: NotificationItem) => void;
}

/** Nút chuông và danh sách thông báo; dùng chung cho Topbar và header Teams. */
export function NotificationBell({ notes: { items, unread, read, readAll }, onOpen }: Props) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const label = unread ? `Thông báo, ${unread} chưa đọc` : "Thông báo";

  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => { if (!box.current?.contains(e.target as Node)) setOpen(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopPropagation(); setOpen(false); } };
    document.addEventListener("pointerdown", away);
    document.addEventListener("keydown", esc, true);
    return () => { document.removeEventListener("pointerdown", away); document.removeEventListener("keydown", esc, true); };
  }, [open]);

  return (
    <div className="nt" ref={box}>
      <button type="button" className="btn icon ghost nt-btn" aria-label={label} title={label} aria-expanded={open} onClick={() => setOpen(!open)}>
        <svg className="i" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.75} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15zM10 21h4" />
        </svg>
        {unread > 0 && <span className="nt-count" aria-hidden="true">{unread > 99 ? "99+" : unread}</span>}
      </button>
      {open && (
        <div className="popover nt-pop" role="dialog" aria-label="Thông báo">
          <div className="pop-head">
            <span>Thông báo{unread > 0 && ` (${unread})`}</span>
            <button type="button" className="btn ghost nt-all" disabled={!unread} onClick={readAll}>Đọc hết</button>
          </div>
          <ul className="nt-list">
            {items.length === 0 && <li className="nt-empty">Chưa có thông báo.</li>}
            {groupNotifications(items).map((g) => (
              <li key={g.key}>
                <button type="button" className={`nt-item ${g.latest.kind}${g.unread ? " unread" : ""}`}
                  onClick={() => { read(g.ids); setOpen(false); onOpen(g.latest); }}>
                  <span className="nt-meta"><b>{KIND[g.latest.kind] ?? "Thông báo"}</b><time>{vnClock(g.latest.created_at)}</time></span>
                  <span className="nt-title">{g.text}</span>
                  {g.latest.body && <span className="nt-body">{g.latest.body}</span>}
                </button>
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}
