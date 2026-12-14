import type { CliName, MessageRow, QuestionPrompt, ToolLogEntry } from "../api/types";
import { cliLetter, formatTime } from "../shared/format";
import { splitMarkdownBlocks } from "../shared/markdown";
import { vi } from "../shared/vi";
import { CodeBlock } from "./CodeBlock";
import { ToolLog } from "./ToolLog";
import { QuestionCard } from "./widgets";

const Q_TAG = /\[OMNICHAT_QUESTION\]([\s\S]*?)\[\/OMNICHAT_QUESTION\]/;

function extractQuestion(content: string): { text: string; embedded: QuestionPrompt | null } {
  const m = Q_TAG.exec(content);
  if (!m) return { text: content, embedded: null };
  let embedded: QuestionPrompt | null = null;
  try {
    const parsed = JSON.parse(m[1]) as QuestionPrompt;
    if (parsed && Array.isArray(parsed.questions)) embedded = parsed;
  } catch {
    /* ignore malformed tag */
  }
  return { text: content.replace(Q_TAG, "").trimEnd(), embedded };
}

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function MessageItem({ msg, streaming = false, tools = [], modelLabel, question, isLastAiBeforeUser = false, onAnswerQuestion, onOpenFile }: {
  msg: MessageRow; streaming?: boolean; tools?: ToolLogEntry[]; modelLabel?: string;
  question?: QuestionPrompt; isLastAiBeforeUser?: boolean; onAnswerQuestion?: (cli: CliName, text: string) => void;
  onOpenFile?: (path: string) => void;
}) {
  if (msg.role === "user") return <div className="msg-user" style={{ whiteSpace: "pre-wrap" }}>{msg.content}</div>;
  const cli = msg.cli ?? "agy";
  const { text, embedded } = extractQuestion(msg.content);
  const activeQuestion = question ?? embedded;
  return <article className={`msg-ai c-${cli}`}>
    <div className="msg-head"><span className="avatar">{cliLetter(cli)}</span><b>{cli}</b>
      {modelLabel && <span>{modelLabel}</span>}<time className="num">{formatTime(msg.created_at)}</time>
    </div>
    {tools.length > 0 && <ToolLog tools={tools} running={streaming} />}
    {/* biome-ignore lint/a11y/useKeyWithClickEvents: Delegate clicks from inner <a> file links. */}
    <div aria-live="polite" aria-atomic="false" onClick={(e) => {
      const link = (e.target as HTMLElement).closest("a[data-file-link]");
      if (link) { e.preventDefault(); const p = link.getAttribute("data-file-link"); if (p) onOpenFile?.(p); }
    }}>
      {splitMarkdownBlocks(text).map((block, index) => block.kind === "html"
        ? <div key={`${msg.id}-${index}`} className="md-body" dangerouslySetInnerHTML={{ __html: block.html }} />
        : <CodeBlock key={`${msg.id}-${index}`} {...block} />)}
      {streaming && <span className="cursor" />}
    </div>
    {activeQuestion && isLastAiBeforeUser && (
      <QuestionCard prompt={activeQuestion} busy={streaming} onAnswer={(ans) => onAnswerQuestion?.(cli, ans)} />
    )}
    {msg.status === "cancelled" && <div className="stopped">{vi.chat.stoppedByUser}</div>}
  </article>;
}
