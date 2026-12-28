import type { ReactNode } from "react";
import type { RoomMember, RoomMessage, RoomTarget } from "../api/rooms";
import { RoomImage } from "./RoomImage";
import { memberLabel, pingState, quoteText, shortSha } from "./pingModel";
import { initial, safeLink, vnClock } from "./roomEvents";

export interface MessageItemProps {
  message: RoomMessage; original?: RoomMessage; members: RoomMember[]; base: string;
  onReply?: (m: RoomMessage) => void; actions?: ReactNode;
  /** Tin này đã có rep do AI viết. */
  aiReplied?: boolean;
  /** Cần để tải ảnh đính kèm. */
  room?: RoomTarget;
}

/** Một tin: trích dẫn tin gốc, máy được ping, trạng thái, ảnh, nhánh, commit và nút thao tác. */
export function MessageItem({ message: m, original, members, base, onReply, actions, room, aiReplied = false }: MessageItemProps) {
  const report = safeLink(m.report_url, base);
  const host = members.some((x) => x.id === m.member_id && x.role === "host");
  const target = members.find((x) => x.id === m.target_member_id);
  const state = m.target_member_id ? pingState(m, aiReplied, target?.display_name ?? "máy kia") : null;
  return (
    <li className="tm-msg">
      <span className={`tm-av${host ? " host" : ""}`} aria-hidden="true">{initial(m.sender_name)}</span>
      <div>
        <div className="tm-meta">
          <b>{m.sender_name}</b><span className="tm-chip">{m.device_label}</span>
          {m.kind === "ai" && <span className="tm-chip tm-ai">AI</span>}
          {m.target_member_id && <>
            <span className="tm-chip tm-auto">→ @{target ? memberLabel(target) : "máy đã rời"}{m.target_kind === "ai" && " (AI)"}</span>
            {state && <span className={`tm-chip tm-ping ${state.tone}`} title={state.tip}>{state.text}</span>}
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
