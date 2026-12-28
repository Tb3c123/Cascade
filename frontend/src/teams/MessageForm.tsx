import { type FormEvent, type KeyboardEvent, useLayoutEffect, useRef, useState } from "react";
import { type RoomMember, type RoomMessage, type RoomTarget, type TargetKind, errorText } from "../api/rooms";
import { CommandMenu, useCommandMenu } from "./CommandMenu";
import { ComposerChips } from "./ComposerChips";
import { ComposerMenu, type PickedReport } from "./ComposerMenu";
import { PingBar } from "./PingBar";
import { commandIssue, parseCommand } from "./chatCommand";
import { quoteText } from "./pingModel";
import { composing, usePing } from "./usePing";
import { useRoomImages } from "./useRoomImages";

export interface Extras { branch?: string; report_url?: string; target_member_id?: string; reply_to_id?: string; attachment_ids?: string[]; target_kind?: TargetKind }

interface Props {
  workspaceId?: string | null;
  placeholder: string;
  members: RoomMember[];
  online: string[];
  selfId: string;
  /** Tin đang được trả lời, hiện thành thanh trích dẫn. */
  replyTo?: RoomMessage;
  onCancelReply?: () => void;
  onSend: (req: Extras & { body: string }) => Promise<void>;
  /** Chỉ Chat chung bật: `room` là nơi tải ảnh lên, `onCreateIssue` nhận phần sau `/viec`. */
  room?: RoomTarget;
  enableAttachments?: boolean;
  enableCommands?: boolean;
  onCreateIssue?: (args: string, extras: Extras) => Promise<void>;
}

export function MessageForm({ workspaceId, placeholder, members, online, selfId, replyTo, onCancelReply, onSend, room, enableAttachments = false, enableCommands = false, onCreateIssue }: Props) {
  const [body, setBody] = useState("");
  const [report, setReport] = useState<PickedReport>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [sharing, setSharing] = useState(false);
  const box = useRef<HTMLTextAreaElement>(null);
  const ping = usePing(members, online, selfId, body, setBody);
  const images = useRoomImages(enableAttachments);
  const menu = useCommandMenu(enableCommands, body, ping.caret, (text, at) => { setBody(text); ping.move(at); box.current?.focus(); });
  const command = enableCommands && onCreateIssue ? parseCommand(body.trim()) : null;
  // Tin chỉ có ảnh được để trống chữ; đã ping máy thì phải nói rõ việc cần làm.
  const sendable = !!body.trim() || (images.items.length > 0 && !ping.target);

  // Ô nhập một hàng, tự cao theo nội dung (giới hạn bằng CSS).
  // biome-ignore lint/correctness/useExhaustiveDependencies: đo lại khi nội dung đổi.
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    el.style.height = "";
    if (el.scrollHeight > el.clientHeight) el.style.height = `${el.scrollHeight + 2}px`;
  }, [body]);

  const send = async (e?: FormEvent) => {
    e?.preventDefault();
    if (!sendable || busy || sharing) return;
    if (command && !commandIssue(command.args, ping.target?.display_name).title) {
      setError("Thêm tiêu đề sau /viec, ví dụ: /viec Sửa nút lọc.");
      return;
    }
    setBusy(true);
    setError("");
    try {
      const sent = room && images.items.length > 0 ? await images.upload(room) : undefined;
      const extras: Extras = { branch: report?.branch || undefined, report_url: report?.url, target_member_id: ping.target?.id, target_kind: ping.target ? ping.targetKind : undefined, reply_to_id: replyTo?.id, attachment_ids: sent?.ids };
      if (command && onCreateIssue) await onCreateIssue(command.args, extras);
      else await onSend({ body: body.trim(), ...extras });
      if (sent) images.remove(sent.keys);
      ping.reset();
      onCancelReply?.();
      setBody("");
      setReport(undefined);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  };
  // Enter gửi, Shift+Enter xuống dòng; không gửi khi bộ gõ tiếng Việt đang ghép chữ.
  const onKey = (e: KeyboardEvent) => {
    if (composing(e) || menu.onKey(e) || ping.onKey(e)) return;
    if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); void send(); }
  };
  const problem = error || images.error;

  return (
    <form className="tm-form" onSubmit={send} onDragOver={images.dragOver} onDrop={images.drop}>
      {problem && <p role="alert" className="tm-error">{problem}</p>}
      {replyTo && (
        <div className="tm-quote">
          <span className="tm-grow">Đang trả lời <b>{replyTo.sender_name}</b>: {quoteText(replyTo.body) || "Ảnh đính kèm"}</span>
          <button type="button" className="tm-x" aria-label="Bỏ trả lời" onClick={onCancelReply}>×</button>
        </div>
      )}
      <ComposerChips images={images.items} report={report} disabled={busy} onRemoveImage={(key) => images.remove([key])} onRemoveReport={() => setReport(undefined)} />
      <PingBar ping={ping} />
      <CommandMenu menu={menu} />
      <div className="tm-compose">
        <ComposerMenu workspaceId={workspaceId} disabled={busy} onFiles={enableAttachments ? images.add : undefined} onBusy={setSharing} onReport={setReport} />
        <button type="button" className="btn tm-tool" aria-label="Ping máy" title="Ping máy" aria-expanded={ping.open} onMouseDown={(e) => e.preventDefault()} onClick={ping.toggle}>@</button>
        <textarea ref={box} aria-label="Tin nhắn" placeholder={placeholder} rows={1} maxLength={20000} value={body} onKeyDown={onKey} onPaste={images.paste}
          onChange={(e) => { setBody(e.target.value); ping.type(e.target.selectionStart); menu.type(); }} onSelect={(e) => ping.move(e.currentTarget.selectionStart)} />
        <button type="submit" className="btn primary" disabled={busy || sharing || !sendable}>{command ? "Tạo việc" : "Gửi"}</button>
      </div>
    </form>
  );
}
