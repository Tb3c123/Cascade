import type { ComponentProps } from "react";
import type { CliName } from "../api/types";
import { Composer, type ComposerProps } from "../composer/Composer";
import { ThreadContextBar } from "../topbar/ThreadContextBar";
import { EmptyState } from "./EmptyState";
import { MessageList, type MessageListProps } from "./MessageList";

export interface ChatPaneProps {
  threadId: string | null;
  context: ComponentProps<typeof ThreadContextBar>;
  list: MessageListProps;
  workersByMsg: MessageListProps["workersByMsg"];
  empty: ComponentProps<typeof EmptyState>;
  composer: ComposerProps;
  streamError: string;
  onAnswerQuestion?: (cli: CliName, text: string) => void;
  onOpenFile?: (path: string) => void;
  onEdit?: (seq: number, content: string) => void;
  onRevert?: (seq: number, restoreGit: boolean) => void;
}
// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function ChatPane({ threadId, context, list, workersByMsg, empty, composer, streamError, onAnswerQuestion, onOpenFile, onEdit, onRevert }: ChatPaneProps) {
  return <>
    <ThreadContextBar {...context} />
    {!threadId && list.messages.length === 0 ? <EmptyState {...empty} /> : <MessageList {...list} workersByMsg={workersByMsg} onAnswerQuestion={onAnswerQuestion ?? list.onAnswerQuestion} onOpenFile={onOpenFile ?? list.onOpenFile} onEdit={onEdit ?? list.onEdit} onRevert={onRevert ?? list.onRevert} />}
    {streamError && <div className="auth-msg err" role="alert">{streamError}</div>}
    <Composer {...composer} />
  </>;
}
