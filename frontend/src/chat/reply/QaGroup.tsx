import type { CliName, MessageRow, QuestionPrompt, ToolLogEntry, WorkerRunEntry } from "../../api/types";
import { splitMarkdownBlocks } from "../../shared/markdown";
import { AiBody } from "./AiBody";
import { AiHead } from "./AiHead";

export interface QaGroupProps {
  parts: MessageRow[];
  streamingMsgId: string | null;
  openIds: Set<string>;
  toolsByMsg: Record<string, ToolLogEntry[]>;
  thinkingByMsg?: Record<string, string>;
  workersByMsg?: Record<string, WorkerRunEntry[]>;
  questionsByMsg?: Record<string, QuestionPrompt>;
  modelByMsg: Record<string, string>;
  onAnswerQuestion?: (cli: CliName, text: string) => Promise<boolean>;
  onOpenFile?: (path: string) => void;
}

/** Chuỗi hỏi–đáp liên tiếp của cùng một CLI hiện trong một khung trả lời. */
export function QaGroup(p: QaGroupProps) {
  const cli = p.parts[0].cli ?? "agy";
  return (
    <article className={`msg-ai c-${cli}`}>
      <AiHead msg={p.parts[0]} modelLabel={p.modelByMsg[p.parts[0].id]} />
      {p.parts.map((msg) =>
        msg.role === "user" ? (
          <div key={msg.id} className="qa-answer">
            <span className="qa-who">Bạn</span>
            {splitMarkdownBlocks(msg.content).map((b, i) =>
              b.kind === "html" ? (
                <div key={`${msg.id}-${i}`} className="md-body" dangerouslySetInnerHTML={{ __html: b.html }} />
              ) : (
                <pre key={`${msg.id}-${i}`}>{msg.content}</pre>
              ),
            )}
          </div>
        ) : (
          <AiBody
            key={msg.id}
            msg={msg}
            streaming={msg.id === p.streamingMsgId}
            tools={p.toolsByMsg[msg.id]}
            workers={p.workersByMsg?.[msg.id]}
            thinking={p.thinkingByMsg?.[msg.id]}
            question={p.questionsByMsg?.[msg.id]}
            isLastAiBeforeUser={p.openIds.has(msg.id)}
            onAnswerQuestion={p.onAnswerQuestion}
            onOpenFile={p.onOpenFile}
          />
        ),
      )}
    </article>
  );
}
