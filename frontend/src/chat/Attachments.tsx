import { useState } from "react";
import type { MessageRow } from "../api/types";
import { vi } from "../shared/vi";

/** Ảnh và tệp đã gửi kèm tin nhắn: ảnh hiện thu nhỏ, bấm để phóng to; tệp khác là liên kết tải. */
export function Attachments({ items }: { items: NonNullable<MessageRow["attachments"]> }) {
  const [big, setBig] = useState<string | null>(null);
  return <div className="msg-atts">
    {items.map((a) => {
      const src = `/api/attachments/${encodeURIComponent(a.id)}`;
      return a.media_type.startsWith("image/")
        ? <button key={a.id} type="button" className={`msg-att-img${big === a.id ? " big" : ""}`} title={a.filename}
            aria-label={vi.chat.viewImage(a.filename)} onClick={() => setBig(big === a.id ? null : a.id)}>
            <img src={src} alt={a.filename} loading="lazy" />
          </button>
        : <a key={a.id} className="msg-att-file" href={src} download={a.filename}>📎 {a.filename}</a>;
    })}
  </div>;
}
