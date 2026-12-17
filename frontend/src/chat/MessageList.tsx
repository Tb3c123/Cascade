import { Fragment, useEffect, useRef } from "react";
// biome-ignore format: Keep the type imports within the file line cap.
import type { CliName, MessageRow, QuestionPrompt, SwitchBannerInfo, ThreadRow, ToolLogEntry, WorkerRunEntry } from "../api/types";
import { vi } from "../shared/vi";
import { ContextGuardBanner } from "./ContextGuardBanner";
import { MessageItem } from "./MessageItem";
import { SwitchBanner } from "./SwitchBanner";
import { QaGroup } from "./reply/QaGroup";
import { groupMessages, replyCli } from "./reply/groupMessages";

export interface MessageListProps {
  messages: MessageRow[];
  streamingMsgId: string | null;
  workersByMsg?: Record<string, WorkerRunEntry[]>;
  toolsByMsg: Record<string, ToolLogEntry[]>;
  banners: SwitchBannerInfo[];
  modelByMsg: Record<string, string>;
  contextGuard: "none" | "warn" | "rollover_due";
  rollingOver: boolean;
  onRollover: () => void;
  activeThread?: ThreadRow | null;
  thinkingByMsg?: Record<string, string>;
  questionsByMsg?: Record<string, QuestionPrompt>;
  onAnswerQuestion?: (cli: CliName, text: string) => Promise<boolean>;
  onOpenFile?: (path: string) => void;
  onEdit?: (seq: number, content: string) => unknown;
  onRevert?: (seq: number, restoreGit: boolean) => unknown;
}
// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function MessageList(props: MessageListProps) {
  const box = useRef<HTMLDivElement>(null);
  const positions = useRef(new Map<SwitchBannerInfo, string>());
  if (props.banners.length === 0) positions.current.clear();
  const latest = props.messages.filter((msg) => msg.role === "assistant").slice(-1)[0]?.id;
  for (const banner of props.banners) {
    if (!positions.current.has(banner)) positions.current.set(banner, props.streamingMsgId ?? latest ?? "");
  }
  // biome-ignore lint/correctness/useExhaustiveDependencies: Scroll after content or banner changes.
  useEffect(() => {
    if (box.current) box.current.scrollTop = box.current.scrollHeight;
  }, [props.messages, props.toolsByMsg, props.thinkingByMsg, props.workersByMsg, props.banners, props.contextGuard]);
  const busy = props.rollingOver || props.streamingMsgId !== null;
  const lastUser = props.messages.map((m) => m.role).lastIndexOf("user");
  const openIds = new Set(props.messages.slice(lastUser + 1).filter((m) => m.role === "assistant").map((m) => m.id));
  const handoff = props.activeThread?.checkpoint_summary;
  return <div className="chat" ref={box}><div className="chat-col">
    {handoff && <details className="handoff-card"><summary>{vi.handoffFrom}</summary><p>{handoff}</p></details>}
    {groupMessages(props.messages, props.questionsByMsg).map((group) => {
      const msg = group[0];
      const idx = props.messages.indexOf(msg);
      return <Fragment key={msg.id}>
      {props.banners.filter((banner) => group.some((m) => positions.current.get(banner) === m.id)).map((banner, index) =>
        <SwitchBanner key={`${msg.id}-${index}`} banner={banner} />)}
      {group.length > 1 ? <QaGroup parts={group} openIds={openIds} streamingMsgId={props.streamingMsgId}
        toolsByMsg={props.toolsByMsg} thinkingByMsg={props.thinkingByMsg} workersByMsg={props.workersByMsg}
        questionsByMsg={props.questionsByMsg} modelByMsg={props.modelByMsg}
        onAnswerQuestion={props.onAnswerQuestion} onOpenFile={props.onOpenFile} />
      : <MessageItem msg={msg} streaming={msg.id === props.streamingMsgId}
        tools={props.toolsByMsg[msg.id]} thinking={props.thinkingByMsg?.[msg.id]} modelLabel={props.modelByMsg[msg.id]}
        workers={props.workersByMsg?.[msg.id]} question={props.questionsByMsg?.[msg.id]} busy={busy}
        workspaceId={props.activeThread?.workspace_id} slashCli={msg.role === "user" ? replyCli(props.messages, idx) ?? undefined : undefined}
        isLastAiBeforeUser={openIds.has(msg.id)}
        onAnswerQuestion={props.onAnswerQuestion} onOpenFile={props.onOpenFile}
        onEdit={props.onEdit} onRevert={props.onRevert} />}
    </Fragment>;
    })}
    {props.contextGuard !== "none" && <ContextGuardBanner level={props.contextGuard}
      busy={props.rollingOver || props.streamingMsgId !== null} running={props.rollingOver} onRollover={props.onRollover} />}
  </div></div>;
}
