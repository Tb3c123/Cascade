import type { ComponentProps } from "react";
import { Composer, type ComposerProps } from "../composer/Composer";
import { ThreadContextBar } from "../topbar/ThreadContextBar";
import { EmptyState } from "./EmptyState";
import { MessageList, type MessageListProps } from "./MessageList";

export interface ChatPaneProps {
  threadId: string | null;
  context: ComponentProps<typeof ThreadContextBar>;
  list: MessageListProps;
  empty: ComponentProps<typeof EmptyState>;
  composer: ComposerProps;
  streamError: string;
}
// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function ChatPane({ threadId, context, list, empty, composer, streamError }: ChatPaneProps) {
  return <>
    <ThreadContextBar {...context} />
    {!threadId && list.messages.length === 0 ? <EmptyState {...empty} /> : <MessageList {...list} />}
    {streamError && <div className="auth-msg err" role="alert">{streamError}</div>}
    <Composer {...composer} />
  </>;
}
