import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import type { AttachmentRow, ExecutionMode, MessageRow, SendMessageReq, SlashItem, WorkspaceInfo } from "../api/types";
import { ContextButton, type ContextButtonProps } from "../context/ContextButton";
import { IconFolder, IconPaperclip } from "../shared/icons";
import { modeHint } from "../shared/modeFlags";
import { vi } from "../shared/vi";
import { AttachmentBar, extractClipboardFiles } from "./AttachmentBar";
import { type PendingUpload, runUploadQueue } from "./uploadQueue";
import { CliModelPicker, type CliModelPickerProps, baseModel } from "./CliModelPicker";
import { MentionMenu } from "./MentionMenu";
import { ModeSegmented } from "./ModeSegmented";
import type { MentionOption } from "./roleMention";
import { SendStopButton } from "./SendStopButton";
import { SlashMenu } from "./slash/SlashMenu";
import { SlashMirror } from "./slash/SlashText";
import { useSlashMenu } from "./slash/useSlashMenu";
import { useMentionMenu } from "./useMentionMenu";
// biome-ignore format: Keep the props within the agreed file line cap.
export interface ComposerProps extends CliModelPickerProps {
  threadId: string | null;
  workspaceId?: string | null; workspaces?: WorkspaceInfo[];
  onSelectWorkspace?: (id: string | null) => void;
  droppedFiles?: { key: number; files: FileList } | null;
  draftInject?: { key: number; text: string } | null;
  mode: ExecutionMode; busy: boolean; disabled?: boolean; context?: ContextButtonProps;
  onChangeMode: (mode: ExecutionMode) => void;
  ensureThread: (content: string) => Promise<string>;
  onSend: (threadId: string, req: SendMessageReq, attachments?: MessageRow["attachments"]) => Promise<boolean>;
  onStop: () => unknown;
}
// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function Composer(p: ComposerProps) {
  const [text, setText] = useState("");
  const [cursor, setCursor] = useState<number | null>(null); const menuId = useId();
  const slash = useSlashMenu(p.workspaceId, p.cli, text, cursor);
  const mention = useMentionMenu(p.workspaceId, text, cursor);
  const [autoFailover, setAutoFailover] = useState(true); const [items, setItems] = useState<AttachmentRow[]>([]);
  const [pending, setPending] = useState<PendingUpload[]>([]); const [uploading, setUploading] = useState(false); const [sending, setSending] = useState(false); const [error, setError] = useState(""); const [previews, setPreviews] = useState<Record<string, string>>({});
  const previewUrls = useRef<Record<string, string>>({}); const mounted = useRef(true);
  const clearPreviews = () => { Object.values(previewUrls.current).forEach(URL.revokeObjectURL); previewUrls.current = {}; setPreviews({}); };
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; Object.values(previewUrls.current).forEach(URL.revokeObjectURL); }; }, []);
  const hlCli = p.cli === "auto" ? (p.settings.rotation_order[0] ?? "agy") : p.cli; const mirror = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null); const area = useRef<HTMLTextAreaElement>(null);
  const pendingCursor = useRef<number | null>(null);
  useEffect(() => { if (!p.draftInject?.text) return; setText((prev) => (prev.trim() ? `${prev.trimEnd()}\n${p.draftInject?.text}` : p.draftInject?.text ?? "")); area.current?.focus(); }, [p.draftInject]);
  useLayoutEffect(() => { if (pendingCursor.current === null) return; area.current?.setSelectionRange(pendingCursor.current, pendingCursor.current); pendingCursor.current = null; });
  const selectSlash = (option: SlashItem) => {
    if (!area.current) return;
    const { nextText, nextCursor } = slash.select(option, text, area.current.selectionStart);
    pendingCursor.current = nextCursor; setText(nextText); setCursor(nextCursor);
  };
  const selectMention = (option: MentionOption) => {
    if (!area.current) return;
    const { nextText, nextCursor } = mention.select(option, text, area.current.selectionStart);
    pendingCursor.current = nextCursor; setText(nextText); setCursor(nextCursor);
  };
  const attachmentThread = useRef<string | null>(null); const scope = useRef(p.threadId); scope.current = p.threadId; const locked = useRef(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: Clear attachments only when the thread changes.
  useEffect(() => {
    if (attachmentThread.current !== p.threadId) { setItems([]); clearPreviews(); }
    setError("");
  }, [p.threadId]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: Measure after the text changes.
  useEffect(() => { if (!area.current) return; area.current.style.height = "auto"; area.current.style.height = `${Math.min(192, area.current.scrollHeight)}px`; }, [text]);
  const activeWs = p.workspaces?.find((w) => w.id === p.workspaceId);
  const upload = async (files: FileList | File[] | null) => {
    if (!files?.length || locked.current) return;
    locked.current = true; setUploading(true); setError("");
    try {
      const list = Array.from(files); const id = p.threadId ?? await p.ensureThread(text || list[0].name);
      attachmentThread.current = id;
      const alive = () => mounted.current && (scope.current === id || scope.current === null);
      await runUploadQueue(list, id, {
        onPendingChange: (next) => { if (alive()) setPending(next); },
        onDone: (item, previewUrl) => {
          if (!alive()) return previewUrl ? URL.revokeObjectURL(previewUrl) : undefined;
          if (previewUrl) { previewUrls.current[item.id] = previewUrl; setPreviews({ ...previewUrls.current }); }
          setItems((old) => [...old, item]);
        },
      });
    } catch { setError(vi.composer.uploadFailed); }
    finally { setPending([]); locked.current = false; setUploading(false); if (input.current) input.current.value = ""; }
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: Each drop key starts one upload.
  useEffect(() => { if (p.droppedFiles) void upload(p.droppedFiles.files); }, [p.droppedFiles?.key]);
  const send = async () => {
    if (locked.current || p.busy || p.disabled || (!text.trim() && !items.length)) return;
    locked.current = true; setSending(true); setError("");
    const prevText = text; const prevItems = items;
    const content = text.trim() || items.map((item) => item.filename).join(", ");
    setText(""); setItems([]); clearPreviews();
    try {
      const id = p.threadId ?? await p.ensureThread(content);
      const activeCli = hlCli;
      const mapped = p.settings.tier_map[p.tier]?.[activeCli];
      const effModel = p.model || (mapped ? baseModel(p.models[activeCli], mapped.model) : (p.models[activeCli][0]?.id ?? ""));
      const effEffort = p.model ? p.effort : (mapped?.effort ?? p.effort);
      const selected = p.models[activeCli].find((m) => m.id === effModel);
      const eff = selected?.efforts.length ? { effort: selected.efforts.includes(effEffort) ? effEffort : selected.efforts[0] } : {};
      const ok = await p.onSend(id, { content, cli: activeCli, tier: p.tier, auto_failover: autoFailover,
        ...(effModel ? { model: effModel } : {}), ...eff, attachment_ids: prevItems.map((item) => item.id) },
        prevItems.map(({ id, filename, media_type }) => ({ id, filename, media_type })));
      if (!ok) { setText(prevText); setItems(prevItems); }
    } catch (err) { setText(prevText); setItems(prevItems); setError(err instanceof Error && err.message ? err.message : vi.chat.sendFailed); }
    finally { locked.current = false; setSending(false); }
  };
  const removeAttachment = (id: string) => {
    URL.revokeObjectURL(previewUrls.current[id]); delete previewUrls.current[id];
    setPreviews({ ...previewUrls.current }); setItems((old) => old.filter((i) => i.id !== id));
  };
  return <div className="composer">
    <AttachmentBar items={items} pending={pending} uploading={uploading} error={error} previews={previews} onRemove={removeAttachment} />
    {slash.open && <SlashMenu id={menuId} options={slash.options} activeIndex={slash.activeIndex} onSelect={selectSlash} />}
    {!slash.open && mention.open && <MentionMenu id={`${menuId}-m`} options={mention.options} activeIndex={mention.activeIndex} onSelect={selectMention} />}
    {(p.threadId !== null || (p.workspaces && p.onSelectWorkspace)) && <div className="composer-loc"><IconFolder />
      {p.threadId === null && p.workspaces && p.onSelectWorkspace ? (
        <select aria-label={vi.composer.workspace} value={p.workspaceId ?? ""} onChange={(e) => p.onSelectWorkspace?.(e.target.value || null)}>
          <option value="">{vi.app.free}</option>{p.workspaces.map((ws) => <option key={ws.id} value={ws.id}>{ws.name}</option>)}
        </select>
      ) : <span className="composer-loc-name">{activeWs ? activeWs.name : vi.app.free}</span>}
      {activeWs?.dir && <span className="composer-loc-path" title={activeWs.dir}>{activeWs.dir}</span>}
    </div>}
    <div className={`composer-input c-${hlCli}`}><SlashMirror ref={mirror} text={text} workspaceId={p.workspaceId} cli={hlCli} />
    <textarea ref={area} onScroll={(e) => { if (mirror.current) mirror.current.scrollTop = e.currentTarget.scrollTop; }} rows={1} disabled={sending} value={text} aria-label={vi.composer.placeholder(p.cli === "auto" ? "Auto" : p.cli)} placeholder={vi.composer.placeholder(p.cli === "auto" ? "Auto" : p.cli)} aria-controls={slash.open ? menuId : undefined} aria-activedescendant={slash.open ? `${menuId}-${slash.activeIndex}` : undefined}
      onFocus={(e) => setCursor(e.currentTarget.selectionStart)} onBlur={() => setCursor(null)}
      onPaste={(e) => { const f = extractClipboardFiles(e); if (f.length) { e.preventDefault(); void upload(f); } }}
      onSelect={(e) => setCursor(e.currentTarget.selectionStart)} onChange={(e) => { setText(e.currentTarget.value); setCursor(e.currentTarget.selectionStart); }}
      onKeyDown={(e) => {
        if (e.nativeEvent.isComposing) return;
        const popup = slash.open ? slash : mention.open ? mention : null;
        if (popup && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
          e.preventDefault(); popup.move(e.key === "ArrowUp" ? -1 : 1);
        } else if (popup && !e.shiftKey && (e.key === "Tab" || e.key === "Enter")) {
          e.preventDefault();
          if (slash.open) selectSlash(slash.options[slash.activeIndex]); else selectMention(mention.options[mention.activeIndex]);
        } else if (popup && e.key === "Escape") { e.preventDefault(); popup.close(); }
        else if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); void send(); }
      }} /></div>
    <input ref={input} type="file" hidden multiple onChange={(e) => void upload(e.target.files)} />
    <small className="mode-hint" aria-live="polite">{modeHint(p.mode, p.cli)}</small><div className="controls"><div className="ctl-scroll">
      <ModeSegmented mode={p.mode} activeCli={p.cli} onChange={p.onChangeMode} />
      <CliModelPicker {...p} />
      <button type="button" className="switch-wrap" role="switch" aria-checked={autoFailover} onClick={() => setAutoFailover(!autoFailover)}><span className="switch" />{vi.composer.failover}</button>
    </div><div className="spacer" />
      {p.context && <ContextButton {...p.context} />}
      <button type="button" id="attach-btn" className="btn icon ghost" aria-label={vi.composer.attach} aria-busy={uploading} disabled={uploading || sending || p.busy || p.disabled} onClick={() => input.current?.click()}><IconPaperclip /></button>
      <SendStopButton running={p.busy} sending={sending} disabled={uploading || sending || !!p.disabled || (!text.trim() && !items.length)} onSend={() => void send()} onStop={p.onStop} />
    </div>
  </div>;
}
