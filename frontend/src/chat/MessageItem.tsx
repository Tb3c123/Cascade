import { useState } from "react";
import type { CliName, MessageRow, QuestionPrompt, ToolLogEntry, WorkerRunEntry } from "../api/types";
import { SlashText } from "../composer/slash/SlashText";
import { useSlashNames } from "../composer/slash/useSlashNames";
import { useBusy } from "../shared/busy/useBusy";
import { Attachments } from "./Attachments";
import { AiBody } from "./reply/AiBody";
import { AiHead } from "./reply/AiHead";

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function MessageItem({ msg, streaming = false, tools = [], workers: liveWorkers, thinking = "", modelLabel, question, isLastAiBeforeUser = false, workspaceId, slashCli, onAnswerQuestion, onOpenFile, onRevert }: {
  msg: MessageRow; streaming?: boolean; tools?: ToolLogEntry[]; workers?: WorkerRunEntry[]; thinking?: string; modelLabel?: string;
  question?: QuestionPrompt; isLastAiBeforeUser?: boolean; workspaceId?: string | null; slashCli?: CliName;
  onAnswerQuestion?: (cli: CliName, text: string) => Promise<boolean>; onOpenFile?: (path: string) => void;
  onRevert?: (seq: number, restoreGit: boolean, content: string) => unknown;
}) {
  const [restoreGit, setRestoreGit] = useState(false);
  const [pending, run] = useBusy();
  const slashNames = useSlashNames(workspaceId, msg.role === "user" ? slashCli : undefined);
  if (msg.role === "user") {
    return <div className="msg-user">
      <div style={{ whiteSpace: "pre-wrap" }}><SlashText text={msg.content} names={slashNames} cli={slashCli} /></div>
      {msg.attachments?.length ? <Attachments items={msg.attachments} /> : null}
      <div className="msg-actions">
        <button type="button" title="Dừng CLI, xóa từ tin nhắn này và đưa chữ về thanh chat" aria-busy={pending === "revert"} disabled={!!pending}
          onClick={() => void run("revert", () => onRevert?.(msg.seq, restoreGit, msg.content))}>Revert</button>
        <label className="msg-git"><input type="checkbox" checked={restoreGit} onChange={(e) => setRestoreGit(e.target.checked)} /> Git</label>
      </div>
    </div>;
  }
  const cli = msg.cli ?? "agy";
  return <article className={`msg-ai c-${cli}`}>
    <AiHead msg={msg} modelLabel={modelLabel} />
    <AiBody msg={msg} streaming={streaming} tools={tools} workers={liveWorkers} thinking={thinking} question={question}
      isLastAiBeforeUser={isLastAiBeforeUser} onAnswerQuestion={onAnswerQuestion} onOpenFile={onOpenFile} />
  </article>;
}
