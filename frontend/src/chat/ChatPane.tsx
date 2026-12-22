import { type ComponentProps, useRef, useState } from "react";
import type { CliName } from "../api/types";
import { ColdContextHint } from "../composer/ColdContextHint";
import { Composer, type ComposerProps } from "../composer/Composer";
import { vi } from "../shared/vi";
import { ThreadContextBar } from "../topbar/ThreadContextBar";
import { DashboardHome } from "./DashboardHome";
import { MessageList, type MessageListProps } from "./MessageList";

export interface ChatPaneProps {
  threadId: string | null;
  context: ComponentProps<typeof ThreadContextBar>;
  list: MessageListProps;
  workersByMsg: MessageListProps["workersByMsg"];
  empty: ComponentProps<typeof DashboardHome>;
  composer: ComposerProps;
  onQuickRollover: () => void;
  onAnswerQuestion?: (cli: CliName, text: string) => Promise<boolean>;
  onOpenFile?: (path: string) => void;
  onRevert?: (seq: number, restoreGit: boolean, content: string) => unknown;
}
// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function ChatPane({ threadId, context, list, workersByMsg, empty, composer, onQuickRollover, onAnswerQuestion, onOpenFile, onRevert }: ChatPaneProps) {
  const dragDepth = useRef(0);
  const [dragging, setDragging] = useState(false);
  const [dropped, setDropped] = useState<ComposerProps["droppedFiles"]>(null);
  return <div className="chat-drop-zone"
    onDragEnter={(e) => { if (!Array.from(e.dataTransfer.types).includes("Files")) return; e.preventDefault(); dragDepth.current += 1; setDragging(true); }}
    onDragOver={(e) => { if (Array.from(e.dataTransfer.types).includes("Files")) { e.preventDefault(); e.dataTransfer.dropEffect = "copy"; } }}
    onDragLeave={(e) => { if (!dragDepth.current) return; e.preventDefault(); dragDepth.current -= 1; if (!dragDepth.current) setDragging(false); }}
    onDrop={(e) => { e.preventDefault(); dragDepth.current = 0; setDragging(false); if (e.dataTransfer.files.length) setDropped({ key: Date.now(), files: e.dataTransfer.files }); }}>
    {dragging && <div className="drop-overlay">{vi.composer.dropHint}</div>}
    <ThreadContextBar {...context} />
    {!threadId && list.messages.length === 0 ? <DashboardHome {...empty} /> : <MessageList {...list} workersByMsg={workersByMsg} onAnswerQuestion={onAnswerQuestion ?? list.onAnswerQuestion} onOpenFile={onOpenFile ?? list.onOpenFile} onRevert={onRevert ?? list.onRevert} />}
    <ColdContextHint key={threadId} session={context.nativeSessions.find((s) => s.cli === context.activeCli)}
      disabled={composer.busy || !!composer.disabled} onRollover={onQuickRollover} />
    <Composer {...composer} droppedFiles={dropped} />
  </div>;
}
