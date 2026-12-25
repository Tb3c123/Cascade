import { useState } from "react";
import { type TeamRoom, errorText, inviteRoom } from "../api/rooms";
import { vnClock } from "./roomEvents";

/** Nút mời của Host: dùng lại mã còn hạn, hết hạn mới sinh mã 72 giờ. */
export function InviteBar({ room }: { room: TeamRoom }) {
  const [code, setCode] = useState<{ invite_code: string; invite_expires_at: number } | null>(null);
  const [open, setOpen] = useState(false);
  const [note, setNote] = useState("");
  const url = `${location.origin}/room/${room.id}`;

  const share = async (renew: boolean) => {
    setOpen(true);
    setNote("");
    try {
      const saved = code ?? { invite_code: room.invite_code ?? "", invite_expires_at: room.invite_expires_at };
      const next = renew || !saved.invite_code || saved.invite_expires_at * 1000 <= Date.now() ? await inviteRoom(room.id) : saved;
      setCode(next);
      try {
        await navigator.clipboard.writeText(`Địa chỉ Room: ${url}\nMã mời: ${next.invite_code}`);
        setNote("Đã chép địa chỉ và mã mời.");
      } catch {
        setNote("Trình duyệt không cho chép tự động, hãy bôi đen để chép.");
      }
    } catch (e) {
      setNote(errorText(e));
    }
  };

  return (
    <div className="tm-invite">
      <button type="button" className="btn tm-outline" aria-expanded={open} onClick={() => (open ? setOpen(false) : void share(false))}>+ Mời (Mã 72h)</button>
      {open && (
        <div className="tm-invite-pop">
          {code && <>
            <code>{url}</code>
            <code className="tm-code">{code.invite_code}</code>
            <span className="tm-muted">Hết hạn {vnClock(code.invite_expires_at)}</span>
          </>}
          {note && <span role="status">{note}</span>}
          <button type="button" className="btn ghost" onClick={() => void share(true)}>Đổi mã mới</button>
        </div>
      )}
    </div>
  );
}
