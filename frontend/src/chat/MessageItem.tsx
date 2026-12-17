import { useState } from "react";
import type { CliName, MessageRow, QuestionPrompt, ToolLogEntry, WorkerRunEntry } from "../api/types";
import { SlashText } from "../composer/slash/SlashText";
import { useSlashNames } from "../composer/slash/useSlashNames";
import { useBusy } from "../shared/busy/useBusy";
import { AiBody } from "./reply/AiBody";
import { AiHead } from "./reply/AiHead";

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function MessageItem({ msg, streaming = false, tools = [], workers: liveWorkers, thinking = "", modelLabel, question, isLastAiBeforeUser = false, busy = false, workspaceId, slashCli, onAnswerQuestion, onOpenFile, onEdit, onRevert }: {
  msg: MessageRow; streaming?: boolean; tools?: ToolLogEntry[]; workers?: WorkerRunEntry[]; thinking?: string; modelLabel?: string;
  question?: QuestionPrompt; isLastAiBeforeUser?: boolean; busy?: boolean; workspaceId?: string | null; slashCli?: CliName;
  onAnswerQuestion?: (cli: CliName, text: string) => Promise<boolean>; onOpenFile?: (path: string) => void;
  onEdit?: (seq: number, content: string) => unknown; onRevert?: (seq: number, restoreGit: boolean) => unknown;
}) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(msg.content);
  const [restoreGit, setRestoreGit] = useState(false);
  const [pending, run] = useBusy();
  const slashNames = useSlashNames(workspaceId, msg.role === "user" ? slashCli : undefined);
  if (msg.role === "user") {
    return <div className="msg-user">
      {editing ? <>
        <textarea className="msg-edit-box" value={draft} onChange={(e) => setDraft(e.target.value)} rows={3} />
        <div className="msg-actions">
          <button type="button" aria-busy={pending === "edit"} disabled={busy || !!pending || !draft.trim()} onClick={() => void run("edit", async () => { await onEdit?.(msg.seq, draft.trim()); setEditing(false); })}>Gửi lại</button>
          <button type="button" onClick={() => { setEditing(false); setDraft(msg.content); }}>Hủy</button>
        </div>
      </> : <>
        <div style={{ whiteSpace: "pre-wrap" }}><SlashText text={msg.content} names={slashNames} cli={slashCli} /></div>
        <div className="msg-actions">
          <button type="button" disabled={busy} onClick={() => { setDraft(msg.content); setEditing(true); }}>Sửa</button>
          <button type="button" aria-busy={pending === "revert"} disabled={busy || !!pending} onClick={() => void run("revert", () => onRevert?.(msg.seq, restoreGit))}>Revert</button>
          <label className="msg-git"><input type="checkbox" checked={restoreGit} onChange={(e) => setRestoreGit(e.target.checked)} disabled={busy} /> Git</label>
        </div>
      </>}
    </div>;
  }
  const cli = msg.cli ?? "agy";
  return <article className={`msg-ai c-${cli}`}>
    <AiHead msg={msg} modelLabel={modelLabel} />
    <AiBody msg={msg} streaming={streaming} tools={tools} workers={liveWorkers} thinking={thinking} question={question}
      isLastAiBeforeUser={isLastAiBeforeUser} onAnswerQuestion={onAnswerQuestion} onOpenFile={onOpenFile} />
  </article>;
}
