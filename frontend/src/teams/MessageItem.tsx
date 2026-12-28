import type { ReactNode } from "react";
import type { RoomMember, RoomMessage, RoomTarget } from "../api/rooms";
import { RoomImage } from "./RoomImage";
import { memberLabel, pingLabel, quoteText, shortSha } from "./pingModel";
import { initial, safeLink, vnClock } from "./roomEvents";

export interface MessageItemProps {
  message: RoomMessage; original?: RoomMessage; members: RoomMember[]; base: string;
  onReply?: (m: RoomMessage) => void; actions?: ReactNode;
  /** Cần để tải ảnh đính kèm. */
  room?: RoomTarget;
}

/** Một tin: trích dẫn tin gốc, máy được ping, trạng thái, ảnh, nhánh, commit và nút thao tác. */
export function MessageItem({ message: m, original, members, base, onReply, actions, room }: MessageItemProps) {
  const report = safeLink(m.report_url, base);
  const host = members.some((x) => x.id === m.member_id && x.role === "host");
  const target = members.find((x) => x.id === m.target_member_id);
  return (
    <li className="tm-msg">
      <span className={`tm-av${host ? " host" : ""}`} aria-hidden="true">{initial(m.sender_name)}</span>
      <div>
        <div className="tm-meta">
          <b>{m.sender_name}</b><span className="tm-chip">{m.device_label}</span>
          {m.target_member_id && <>
            <span className="tm-chip tm-auto">→ @{target ? memberLabel(target) : "máy đã rời"}</span>
            {m.ping_status && <span className={`tm-chip tm-ping ${m.ping_status}`}>{pingLabel(m.ping_status)}</span>}
          </>}
          <time>{vnClock(m.created_at)}</time>
        </div>
        {m.reply_to_id && (
          <blockquote className="tm-quote">
            {original ? <span><b>{original.sender_name}</b>: {quoteText(original.body) || "Ảnh đính kèm"}</span> : "Tin gốc không còn hiển thị."}
          </blockquote>
        )}
        {m.body && <p>{m.body}</p>}
        {room && !!m.attachments?.length && (
          <div className="tm-imgs">{m.attachments.map((a) => <RoomImage key={a.id} room={room} image={a} />)}</div>
        )}
        {(m.branch || m.commit_sha || report) && (
          <div className="tm-meta">
            {m.branch && <code className="tm-chip">⎇ {m.branch}</code>}
            {m.commit_sha && <code className="tm-chip" title={m.commit_sha}>commit {shortSha(m.commit_sha)}</code>}
            {report && <a href={report} target="_blank" rel="noopener noreferrer">Xem báo cáo</a>}
          </div>
        )}
        {onReply && (
          <div className="tm-meta tm-msg-actions">
            <button type="button" className="btn ghost" onClick={() => onReply(m)}>Trả lời</button>
            {actions}
          </div>
        )}
      </div>
    </li>
  );
}
