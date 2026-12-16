import { useState } from "react";
import type { CliName, MessageRow, QuestionPrompt, ToolLogEntry, WorkerRunEntry } from "../api/types";
import { useBusy } from "../shared/busy/useBusy";
import { clickedFileRef, extractArtifacts } from "../shared/fileRefs";
import { cliLetter, formatTime } from "../shared/format";
import { splitMarkdownBlocks } from "../shared/markdown";
import { vi } from "../shared/vi";
import { CodeBlock } from "./CodeBlock";
import { ToolLog } from "./ToolLog";
import { QuestionCard, SubAgentCard, ThinkingBox } from "./widgets";
import { extractWorkers } from "./workerRuns";

const T_TAG = /\[CASCADE_THINKING\]([\s\S]*?)\[\/CASCADE_THINKING\]/g;
const Q_TAG = /\[CASCADE_QUESTION\]([\s\S]*?)\[\/CASCADE_QUESTION\]/;
function extractThinking(content: string): { clean: string; extracted: string } {
  const parts: string[] = [];
  const clean = content
    .replace(T_TAG, (_, inner: string) => {
      if (inner.trim()) parts.push(inner.trim());
      return "";
    })
    .trimStart();
  return { clean, extracted: parts.join("\n\n") };
}

function extractQuestion(content: string): { text: string; embedded: QuestionPrompt | null } {
  const m = Q_TAG.exec(content);
  if (!m) return { text: content, embedded: null };
  let embedded: QuestionPrompt | null = null;
  try {
    const parsed = JSON.parse(m[1]) as QuestionPrompt;
    if (parsed?.questions?.every((q) => q.options?.every((o) => o.label))) embedded = parsed;
  } catch {
    /* ignore malformed tag */
  }
  return { text: content.replace(Q_TAG, "").trimEnd(), embedded };
}

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function MessageItem({ msg, streaming = false, tools = [], workers: liveWorkers, thinking = "", modelLabel, question, isLastAiBeforeUser = false, busy = false, onAnswerQuestion, onOpenFile, onEdit, onRevert }: {
  msg: MessageRow; streaming?: boolean; tools?: ToolLogEntry[]; workers?: WorkerRunEntry[]; thinking?: string; modelLabel?: string;
  question?: QuestionPrompt; isLastAiBeforeUser?: boolean; busy?: boolean;
  onAnswerQuestion?: (cli: CliName, text: string) => Promise<boolean>; onOpenFile?: (path: string) => void;
  onEdit?: (seq: number, content: string) => unknown; onRevert?: (seq: number, restoreGit: boolean) => unknown;
}) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(msg.content);
  const [restoreGit, setRestoreGit] = useState(false);
  const [pending, run] = useBusy();
  if (msg.role === "user") {
    return <div className="msg-user">
      {editing ? <>
        <textarea className="msg-edit-box" value={draft} onChange={(e) => setDraft(e.target.value)} rows={3} />
        <div className="msg-actions">
          <button type="button" aria-busy={pending === "edit"} disabled={busy || !!pending || !draft.trim()} onClick={() => void run("edit", async () => { await onEdit?.(msg.seq, draft.trim()); setEditing(false); })}>Gửi lại</button>
          <button type="button" onClick={() => { setEditing(false); setDraft(msg.content); }}>Hủy</button>
        </div>
      </> : <>
        <div style={{ whiteSpace: "pre-wrap" }}>{msg.content}</div>
        <div className="msg-actions">
          <button type="button" disabled={busy} onClick={() => { setDraft(msg.content); setEditing(true); }}>Sửa</button>
          <button type="button" aria-busy={pending === "revert"} disabled={busy || !!pending} onClick={() => void run("revert", () => onRevert?.(msg.seq, restoreGit))}>Revert</button>
          <label className="msg-git"><input type="checkbox" checked={restoreGit} onChange={(e) => setRestoreGit(e.target.checked)} disabled={busy} /> Git</label>
        </div>
      </>}
    </div>;
  }
  const cli = msg.cli ?? "agy";
  const { clean: content, workers: savedWorkers } = extractWorkers(msg.content);
  const workers = liveWorkers?.length ? liveWorkers : savedWorkers;
  const { clean, extracted } = extractThinking(content);
  const { text, embedded } = extractQuestion(clean);
  const thinkingText = thinking || extracted;
  const thinkingStreaming = streaming && !text.trim();
  const activeQuestion = question ?? embedded;
  const artifacts = extractArtifacts(text);
  return <article className={`msg-ai c-${cli}`}>
    <div className="msg-head"><span className="avatar">{cliLetter(cli)}</span><b>{cli}</b>
      {modelLabel && <span>{modelLabel}</span>}<time className="num">{formatTime(msg.created_at)}</time>
    </div>
    {tools.length > 0 && <ToolLog tools={tools} running={streaming} />}
    {(thinkingText || thinkingStreaming) && <ThinkingBox text={thinkingText} streaming={thinkingStreaming} />}
    {/* biome-ignore lint/a11y/useKeyWithClickEvents: Delegate clicks from inner <a> file links. */}
    <div aria-live="polite" aria-atomic="false" onClick={(e) => {
      const hit = clickedFileRef(e.target);
      if (hit) { e.preventDefault(); if (hit.ref) onOpenFile?.(hit.ref); }
    }}>
      {workers.map((w) => <SubAgentCard key={w.worker_id} worker={w} />)}
      {splitMarkdownBlocks(text).map((block, index) => block.kind === "html"
        ? <div key={`${msg.id}-${index}`} className="md-body" dangerouslySetInnerHTML={{ __html: block.html }} />
        : <CodeBlock key={`${msg.id}-${index}`} {...block} />)}
      {streaming && <span className="cursor" />}
    </div>
    {artifacts.length > 0 && onOpenFile && (
      <div className="artifact-cards" aria-label="Tài liệu liên quan">
        {artifacts.map((a) => (
          <button key={a.path} type="button" className="artifact-card" title={a.path} onClick={() => onOpenFile(a.path)}>
            📄 <span>{a.label}</span>
          </button>
        ))}
      </div>
    )}
    {activeQuestion && isLastAiBeforeUser && (
      <QuestionCard prompt={activeQuestion} busy={streaming} onAnswer={(ans) => onAnswerQuestion?.(cli, ans) ?? Promise.resolve(false)} />
    )}
    {msg.status === "cancelled" && <div className="stopped">{vi.chat.stoppedByUser}</div>}
  </article>;
}
