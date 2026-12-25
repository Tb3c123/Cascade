import { type FormEvent, type KeyboardEvent, useState } from "react";
import type { TeamAgent } from "../api/roomIssues";
import { errorText } from "../api/rooms";
import { ProjectReportPicker } from "./ProjectReportPicker";
import { MentionBar } from "./issues/MentionBar";
import { useMention } from "./issues/useMention";

interface Props {
  workspaceId?: string | null;
  placeholder: string;
  /** Có truyền thì bật `@mention` để đánh thức Agent. */
  agents?: TeamAgent[];
  onSend: (req: { body: string; branch?: string; report_url?: string; mention_agent_ids?: string[] }) => Promise<void>;
}

export function MessageForm({ workspaceId, placeholder, agents, onSend }: Props) {
  const [body, setBody] = useState("");
  const [branch, setBranch] = useState("");
  const [report, setReport] = useState("");
  const [extra, setExtra] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [sharing, setSharing] = useState(false);
  const mention = useMention(agents ?? [], body, setBody);

  const send = async (e?: FormEvent) => {
    e?.preventDefault();
    if (!body.trim() || busy || sharing) return;
    setBusy(true);
    try {
      await onSend({ body: body.trim(), branch: branch.trim() || undefined, report_url: report.trim() || undefined, mention_agent_ids: mention.ids.length ? mention.ids : undefined });
      mention.reset();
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
    if (agents && mention.onKey(e)) return;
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
      {agents && <MentionBar mention={mention} />}
      <div className="tm-row">
        <button type="button" className="btn tm-outline" aria-pressed={extra} title="Gắn nhánh hoặc link báo cáo" aria-label="Gắn nhánh hoặc link báo cáo" onClick={() => setExtra(!extra)}>⎇</button>
        <textarea aria-label="Tin nhắn" placeholder={placeholder} rows={2} maxLength={20000} value={body} onKeyDown={onKey}
          onChange={(e) => { setBody(e.target.value); mention.type(e.target.selectionStart); }} onSelect={(e) => mention.move(e.currentTarget.selectionStart)} />
        <button type="submit" className="btn primary" disabled={busy || sharing || !body.trim()}>Gửi</button>
      </div>
    </form>
  );
}
