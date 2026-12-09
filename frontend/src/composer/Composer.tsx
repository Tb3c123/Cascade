import { useEffect, useRef, useState } from "react";
import { uploadAttachment } from "../api";
import type { AttachmentRow, ExecutionMode, SendMessageReq } from "../api/types";
import { IconPaperclip, IconSend, IconStop } from "../shared/icons";
import { vi } from "../shared/vi";
import { AttachmentBar } from "./AttachmentBar";
import { CliModelPicker, type CliModelPickerProps } from "./CliModelPicker";
import { ModeSegmented } from "./ModeSegmented";

export interface ComposerProps
  extends Omit<CliModelPickerProps, "model" | "effort" | "onChangeModel" | "onChangeEffort"> {
  threadId: string | null;
  mode: ExecutionMode;
  busy: boolean;
  disabled?: boolean;
  onChangeMode: (mode: ExecutionMode) => void;
  ensureThread: (content: string) => Promise<string>;
  onSend: (threadId: string, req: SendMessageReq) => Promise<boolean>;
  onStop: () => void;
}
// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function Composer(p: ComposerProps) {
  const [text, setText] = useState("");
  const [model, setModel] = useState("");
  const [effort, setEffort] = useState<"low" | "medium" | "high">("medium");
  const [autoFailover, setAutoFailover] = useState(true);
  const [items, setItems] = useState<AttachmentRow[]>([]);
  const [uploading, setUploading] = useState(false);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const area = useRef<HTMLTextAreaElement>(null);
  const attachmentThread = useRef<string | null>(null);
  const scope = useRef(p.threadId);
  scope.current = p.threadId;
  const locked = useRef(false);
  useEffect(() => {
    if (attachmentThread.current !== p.threadId) setItems([]);
    setError("");
  }, [p.threadId]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: Reset model when the CLI changes.
  useEffect(() => {
    setModel("");
  }, [p.cli]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: Measure after the text changes.
  useEffect(() => {
    if (!area.current) return;
    area.current.style.height = "auto";
    area.current.style.height = `${Math.min(192, area.current.scrollHeight)}px`;
  }, [text]);
  const upload = async (files: FileList | null) => {
    if (!files?.length || locked.current) return;
    locked.current = true;
    setUploading(true);
    setError("");
    try {
      const id = p.threadId ?? await p.ensureThread(text || files[0].name);
      attachmentThread.current = id;
      for (const file of Array.from(files)) {
        const item = await uploadAttachment(id, file);
        if (scope.current === id || scope.current === null) setItems((old) => [...old, item]);
      }
    } catch { setError(vi.composer.uploadFailed); }
    finally {
      locked.current = false;
      setUploading(false);
      if (input.current) input.current.value = "";
    }
  };
  const send = async () => {
    if (locked.current || p.busy || p.disabled || (!text.trim() && !items.length)) return;
    locked.current = true;
    setSending(true);
    setError("");
    const content = text.trim() || items.map((item) => item.filename).join(", ");
    try {
      const id = p.threadId ?? await p.ensureThread(content);
      const selected = p.cli === "auto" ? undefined : p.models[p.cli].find((m) => m.id === model);
      const ok = await p.onSend(id, { content, cli: p.cli, tier: p.tier, auto_failover: autoFailover,
        ...(p.cli !== "auto" && model ? { model } : {}),
        ...(selected?.efforts.length ? { effort: selected.efforts.includes(effort) ? effort : selected.efforts[0] } : {}),
        attachment_ids: items.map((item) => item.id) });
      if (ok) { setText(""); setItems([]); }
    } catch { setError(vi.chat.sendFailed); }
    finally { locked.current = false; setSending(false); }
  };
  return <div className="composer">
    <AttachmentBar items={items} uploading={uploading} error={error} onRemove={(id) => setItems(items.filter((i) => i.id !== id))} />
    <textarea ref={area} rows={1} disabled={sending} value={text} aria-label={vi.composer.placeholder(p.cli === "auto" ? "Auto" : p.cli)}
      placeholder={vi.composer.placeholder(p.cli === "auto" ? "Auto" : p.cli)} onChange={(e) => setText(e.target.value)}
      onKeyDown={(e) => {
        if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); void send(); }
      }} />
    <input ref={input} type="file" hidden multiple onChange={(e) => void upload(e.target.files)} />
    <div className="controls"><div className="ctl-scroll">
      <ModeSegmented mode={p.mode} activeCli={p.cli} onChange={p.onChangeMode} />
      <CliModelPicker {...p} model={model} effort={effort} onChangeModel={setModel} onChangeEffort={setEffort} />
      <button type="button" className="switch-wrap" role="switch" aria-checked={autoFailover}
        onClick={() => setAutoFailover(!autoFailover)}><span className="switch" />{vi.composer.failover}</button>
    </div><div className="spacer" />
      <button type="button" id="attach-btn" className="btn icon ghost" aria-label={vi.composer.attach}
        disabled={uploading || sending || p.busy || p.disabled} onClick={() => input.current?.click()}><IconPaperclip /></button>
      {p.busy ? <button type="button" id="stop-btn" className="btn danger round" aria-label={vi.composer.stop}
        onClick={p.onStop}><IconStop /></button> :
        <button type="button" id="send-btn" className="btn primary round" aria-label={vi.composer.send}
          disabled={uploading || sending || p.disabled || (!text.trim() && !items.length)} onClick={() => void send()}><IconSend /></button>}
    </div>
  </div>;
}
