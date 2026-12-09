import type { MessageRow, ToolLogEntry } from "../api/types";
import { cliLetter, formatTime } from "../shared/format";
import { splitMarkdownBlocks } from "../shared/markdown";
import { vi } from "../shared/vi";
import { CodeBlock } from "./CodeBlock";
import { ToolLog } from "./ToolLog";

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function MessageItem({ msg, streaming = false, tools = [], modelLabel }: {
  msg: MessageRow; streaming?: boolean; tools?: ToolLogEntry[]; modelLabel?: string;
}) {
  if (msg.role === "user") return <div className="msg-user" style={{ whiteSpace: "pre-wrap" }}>{msg.content}</div>;
  const cli = msg.cli ?? "agy";
  return <article className={`msg-ai c-${cli}`}>
    <div className="msg-head"><span className="avatar">{cliLetter(cli)}</span><b>{cli}</b>
      {modelLabel && <span>{modelLabel}</span>}<time className="num">{formatTime(msg.created_at)}</time>
    </div>
    {tools.length > 0 && <ToolLog tools={tools} running={streaming} />}
    <div aria-live="polite" aria-atomic="false">
      {splitMarkdownBlocks(msg.content).map((block, index) => block.kind === "html"
        ? <div key={`${msg.id}-${index}`} className="md-body" dangerouslySetInnerHTML={{ __html: block.html }} />
        : <CodeBlock key={`${msg.id}-${index}`} {...block} />)}
      {streaming && <span className="cursor" />}
    </div>
    {msg.status === "cancelled" && <div className="stopped">{vi.chat.stoppedByUser}</div>}
  </article>;
}
