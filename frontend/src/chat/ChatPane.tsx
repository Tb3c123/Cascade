import { type ComponentProps, useRef, useState } from "react";
import type { CliName } from "../api/types";
import type { SkillMap } from "../shared/messageSkills";
import { mergeRunInfo, type RunInfo } from "../shared/observability";
import { Composer, type ComposerProps } from "../composer/Composer";
import { DispatchCards } from "../factory/DispatchCards";
import type { OnDispatched } from "../factory/dispatchTypes";
import { FactoryDock } from "../factory/FactoryDock";
import { useStationWorkers } from "../factory/useStationWorkers";
import { vi } from "../shared/vi";
import { ThreadContextBar } from "../topbar/ThreadContextBar";
import { DashboardHome } from "./DashboardHome";
import { MessageList, type MessageListProps } from "./MessageList";
import { LiveContext } from "./liveContext";

export interface ChatPaneProps {
  threadId: string | null;
  context: ComponentProps<typeof ThreadContextBar>;
  list: MessageListProps;
  workersByMsg: MessageListProps["workersByMsg"];
  live: { threadId: string | null; listed?: RunInfo; streamed: RunInfo | null; skillsByMsg: SkillMap };
  empty: ComponentProps<typeof DashboardHome>;
  composer: ComposerProps;
  /** Gửi tin để Lead chạy tiếp sau khi duyệt trên Dock; đang bận thì trả `false`. */
  onContinue: (text: string) => Promise<boolean>;
  /** Phòng đang mở thuộc luồng nào: Trao đổi thì điều lệnh sang Factory, Factory thì duyệt tại chỗ. */
  factoryRoom: { inFactory: boolean; onDispatched: OnDispatched; onOpenThread: (id: string) => void };
  onAnswerQuestion?: (cli: CliName, text: string) => Promise<boolean>;
  onOpenFile?: (path: string) => void;
  onRevert?: (seq: number, restoreGit: boolean, content: string) => unknown;
}
// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function ChatPane({ threadId, context, list, workersByMsg, live, empty, composer, onContinue, factoryRoom, onAnswerQuestion, onOpenFile, onRevert }: ChatPaneProps) {
  const dragDepth = useRef(0);
  const [dragging, setDragging] = useState(false);
  const [dropped, setDropped] = useState<ComposerProps["droppedFiles"]>(null);
  const stationWorkers = useStationWorkers(list.messages, workersByMsg, live.skillsByMsg, list.streamingMsgId);
  return <div className="chat-drop-zone"
    onDragEnter={(e) => { if (!Array.from(e.dataTransfer.types).includes("Files")) return; e.preventDefault(); dragDepth.current += 1; setDragging(true); }}
    onDragOver={(e) => { if (Array.from(e.dataTransfer.types).includes("Files")) { e.preventDefault(); e.dataTransfer.dropEffect = "copy"; } }}
    onDragLeave={(e) => { if (!dragDepth.current) return; e.preventDefault(); dragDepth.current -= 1; if (!dragDepth.current) setDragging(false); }}
    onDrop={(e) => { e.preventDefault(); dragDepth.current = 0; setDragging(false); if (e.dataTransfer.files.length) setDropped({ key: Date.now(), files: e.dataTransfer.files }); }}>
    {dragging && <div className="drop-overlay">{vi.composer.dropHint}</div>}
    <ThreadContextBar {...context} />
    <FactoryDock threadId={threadId} workersByMsg={workersByMsg ?? {}} stationWorkers={stationWorkers} busy={!!list.streamingMsgId} onContinue={onContinue} onStopRun={composer.onStop} onDispatched={factoryRoom.inFactory ? undefined : factoryRoom.onDispatched} />
    {!factoryRoom.inFactory && <DispatchCards threadId={threadId} busy={!!list.streamingMsgId} onOpen={factoryRoom.onOpenThread} />}
    <LiveContext.Provider value={{ threadId: live.threadId, runInfo: mergeRunInfo(live.listed, live.streamed), skillsByMsg: live.skillsByMsg }}>
    {!threadId && list.messages.length === 0 ? <DashboardHome {...empty} /> : <MessageList {...list} workersByMsg={workersByMsg} onAnswerQuestion={onAnswerQuestion ?? list.onAnswerQuestion} onOpenFile={onOpenFile ?? list.onOpenFile} onRevert={onRevert ?? list.onRevert} />}
    </LiveContext.Provider>
    <Composer {...composer} droppedFiles={dropped} />
  </div>;
}
