import { type FormEvent, type KeyboardEvent, useState } from "react";
import { type RoomWsEvent, errorText, sendMessage } from "../api/rooms";
import { ProjectReportPicker } from "./ProjectReportPicker";
import type { RoomEntry } from "./TeamsView";

export function MessageForm({ room, channelId, workspaceId, apply }: { room: RoomEntry; channelId: string; workspaceId?: string | null; apply: (ev: RoomWsEvent) => void }) {
  const [body, setBody] = useState("");
  const [branch, setBranch] = useState("");
  const [report, setReport] = useState("");
  const [extra, setExtra] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [sharing, setSharing] = useState(false);

  const send = async (e?: FormEvent) => {
    e?.preventDefault();
    if (!body.trim() || busy || sharing) return;
    setBusy(true);
    try {
      const message = await sendMessage(room, { channel_id: channelId, body: body.trim(), branch: branch.trim() || undefined, report_url: report.trim() || undefined });
      apply({ type: "message_created", message });
      setBody("");
      setBranch("");
      setReport("");
      setError("");
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  };
  // Enter gửi, Shift+Enter xuống dòng; không gửi khi bộ gõ tiếng Việt đang ghép chữ.
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); void send(); }
  };

  return (
    <form className="tm-form" onSubmit={send}>
      {error && <p role="alert" className="tm-error">{error}</p>}
      {extra && (
        <div className="tm-row">
          <input aria-label="Nhánh Git" placeholder="Nhánh Git (vd. fix/rsvp-375)" maxLength={200} value={branch} onChange={(e) => setBranch(e.target.value)} />
          <input aria-label="Link báo cáo" placeholder="Link báo cáo https://…" maxLength={2000} value={report} onChange={(e) => setReport(e.target.value)} />
        </div>
      )}
      {extra && workspaceId && (
        <ProjectReportPicker workspaceId={workspaceId} onBusy={setSharing}
          onPick={(url, git) => { setReport(url); setBranch((b) => b || git); }} />
      )}
      <div className="tm-row">
        <button type="button" className="btn tm-outline" aria-pressed={extra} title="Gắn nhánh hoặc link báo cáo" aria-label="Gắn nhánh hoặc link báo cáo" onClick={() => setExtra(!extra)}>⎇</button>
        <textarea aria-label="Tin nhắn" placeholder="Nhắn cả phòng…" rows={2} maxLength={20000} value={body} onChange={(e) => setBody(e.target.value)} onKeyDown={onKey} />
        <button type="submit" className="btn primary" disabled={busy || sharing || !body.trim()}>Gửi</button>
      </div>
    </form>
  );
}
