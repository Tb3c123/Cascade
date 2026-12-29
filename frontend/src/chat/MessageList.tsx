import { Fragment, useCallback, useEffect, useRef, useState } from "react";
// biome-ignore format: Keep the type imports within the file line cap.
import type { CliName, MessageRow, QuestionPrompt, SwitchBannerInfo, ThreadRow, ThreadSegment, ToolLogEntry, WorkerRunEntry } from "../api/types";
import { vi } from "../shared/vi";
import { MessageItem } from "./MessageItem";
import { OlderButton, type OlderProps } from "./OlderButton";
import { SegmentDivider } from "./SegmentDivider";
import { SwitchBanner } from "./SwitchBanner";
import { QaGroup } from "./reply/QaGroup";
import { groupMessages, replyCli } from "./reply/groupMessages";
import { segmentDividers } from "./segmentModel";
import { useOlderScroll } from "./useOlderScroll";

export interface MessageListProps extends OlderProps {
  messages: MessageRow[];
  streamingMsgId: string | null;
  workersByMsg?: Record<string, WorkerRunEntry[]>;
  toolsByMsg: Record<string, ToolLogEntry[]>;
  banners: SwitchBannerInfo[];
  modelByMsg: Record<string, string>;
  segments?: ThreadSegment[];
  activeThread?: ThreadRow | null;
  /** Chat tiếp nối của chat đang mở, nếu có. */
  continuation?: ThreadRow;
  onOpenThread?: (id: string) => unknown;
  thinkingByMsg?: Record<string, string>;
  questionsByMsg?: Record<string, QuestionPrompt>;
  onAnswerQuestion?: (cli: CliName, text: string) => Promise<boolean>;
  onOpenFile?: (path: string) => void;
  onRevert?: (seq: number, restoreGit: boolean, content: string) => unknown;
}
// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function MessageList(props: MessageListProps) {
  const box = useRef<HTMLDivElement>(null);
  const col = useRef<HTMLDivElement>(null);
  /** Vị trí vừa tự cuộn tới; `onScroll` bỏ qua sự kiện do chính lệnh cuộn đó sinh ra. */
  const programmatic = useRef<number | null>(null);
  const stick = useRef(true);
  const lastTop = useRef(0);
  const touchY = useRef(0);
  const lastSentId = useRef("");
  const threadRef = useRef<string | undefined>(undefined);
  const [away, setAway] = useState(false);
  const onScroll = () => {
    const el = box.current;
    if (!el) return;
    const movedUp = el.scrollTop < lastTop.current;
    lastTop.current = el.scrollTop;
    if (movedUp && el.scrollTop < 120 && !props.olderFailed) void props.loadOlder?.();
    // Người dùng kéo lên (thấp hơn vị trí tự cuộn) thì vẫn được ghi nhận, kể cả khi đang stream.
    if (programmatic.current !== null && el.scrollTop >= programmatic.current - 1) return;
    // Gần đáy mà đang đi lên thì không bám lại, nếu không cú nhích nhẹ < 80px bị kéo ngược xuống.
    if (el.scrollHeight - el.scrollTop - el.clientHeight >= 80) stick.current = false;
    else if (!movedUp) {
      stick.current = true;
      setAway(false);
    }
  };
  /** Chủ đích cuộn lên (lăn chuột, vuốt): ngừng bám đáy ngay, trước cả sự kiện `scroll`. */
  const release = () => {
    if (!box.current || box.current.scrollTop <= 0) return;
    stick.current = false;
    setAway(true);
  };
  const pin = useCallback(() => {
    const el = box.current;
    if (!el) return;
    el.scrollTop = el.scrollHeight;
    programmatic.current = el.scrollTop;
    lastTop.current = el.scrollTop;
    requestAnimationFrame(() => { programmatic.current = null; });
  }, []);
  const toBottom = () => {
    stick.current = true;
    setAway(false);
    pin();
  };
  // Chiều cao đổi sau khi render (ảnh tải xong, mở thẻ worker, đổi bề rộng khung) vẫn bám đáy.
  useEffect(() => {
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => { if (stick.current) pin(); });
    if (col.current) observer.observe(col.current);
    if (box.current) observer.observe(box.current);
    return () => observer.disconnect();
  }, [pin]);
  useOlderScroll(box, props.messages, (top) => { lastTop.current = top; });
  const positions = useRef(new Map<SwitchBannerInfo, string>());
  if (props.banners.length === 0) positions.current.clear();
  const latest = props.messages.filter((msg) => msg.role === "assistant").slice(-1)[0]?.id;
  for (const banner of props.banners) {
    if (!positions.current.has(banner)) positions.current.set(banner, props.streamingMsgId ?? latest ?? "");
  }
  // biome-ignore lint/correctness/useExhaustiveDependencies: Scroll after content or banner changes.
  useEffect(() => {
    const switched = threadRef.current !== props.activeThread?.id;
    if (switched) threadRef.current = props.activeThread?.id;
    // Gửi tin chèn cùng lúc [user, assistant] nên phải tìm tin người dùng cuối, không xét phần tử cuối.
    const sent = [...props.messages].reverse().find((m) => m.role === "user");
    const isNew = sent !== undefined && sent.id !== lastSentId.current;
    if (isNew) lastSentId.current = sent.id;
    // Chỉ tin tạm ("pending") là vừa gửi; nạp lại từ máy chủ đổi id nhưng không được kéo xuống đáy.
    if (switched || (isNew && sent.status === "pending")) {
      stick.current = true;
      setAway(false);
    }
    if (stick.current) pin();
    else setAway(true);
    // Thêm một lượt sau lần dựng khung đầu tiên của chat vừa mở.
    if (switched) requestAnimationFrame(() => { if (stick.current) pin(); });
  }, [props.messages, props.toolsByMsg, props.thinkingByMsg, props.workersByMsg, props.banners, props.activeThread?.id]);
  const lastUser = props.messages.map((m) => m.role).lastIndexOf("user");
  const openIds = new Set(props.messages.slice(lastUser + 1).filter((m) => m.role === "assistant").map((m) => m.id));
  const handoff = props.activeThread?.checkpoint_summary;
  const dividers = segmentDividers(props.segments, props.messages);
  return <div className="chat-wrap"><div className="chat" ref={box} onScroll={onScroll}
    onWheel={(e) => { if (e.deltaY < 0) release(); }}
    onTouchStart={(e) => { touchY.current = e.touches[0].clientY; }}
    onTouchMove={(e) => { if (e.touches[0].clientY > touchY.current + 4) release(); }}><div className="chat-col" ref={col}>
    {props.hasOlder && <OlderButton shown={props.messages.length} total={props.totalCount ?? 0} busy={props.loadingOlder}
      onLoad={() => void props.loadOlder?.()} />}
    {handoff && <details className="handoff-card"><summary>{vi.handoffFrom}</summary><p>{handoff}</p></details>}
    {groupMessages(props.messages, props.questionsByMsg).map((group) => {
      const msg = group[0];
      const idx = props.messages.indexOf(msg);
      return <Fragment key={msg.id}>
      {group.map((m) => { const d = dividers.get(m.id); return d && <SegmentDivider key={d.segment.id} {...d} />; })}
      {props.banners.filter((banner) => group.some((m) => positions.current.get(banner) === m.id)).map((banner, index) =>
        <SwitchBanner key={`${msg.id}-${index}`} banner={banner} />)}
      {group.length > 1 ? <QaGroup parts={group} openIds={openIds} streamingMsgId={props.streamingMsgId}
        toolsByMsg={props.toolsByMsg} thinkingByMsg={props.thinkingByMsg} workersByMsg={props.workersByMsg}
        questionsByMsg={props.questionsByMsg} modelByMsg={props.modelByMsg}
        onAnswerQuestion={props.onAnswerQuestion} onOpenFile={props.onOpenFile} />
      : <MessageItem msg={msg} streaming={msg.id === props.streamingMsgId}
        tools={props.toolsByMsg[msg.id]} thinking={props.thinkingByMsg?.[msg.id]} modelLabel={props.modelByMsg[msg.id]}
        workers={props.workersByMsg?.[msg.id]} question={props.questionsByMsg?.[msg.id]}
        workspaceId={props.activeThread?.workspace_id} slashCli={msg.role === "user" ? replyCli(props.messages, idx) ?? undefined : undefined}
        isLastAiBeforeUser={openIds.has(msg.id)}
        onAnswerQuestion={props.onAnswerQuestion} onOpenFile={props.onOpenFile}
        onRevert={props.onRevert} />}
    </Fragment>;
    })}
    {props.continuation && <div className="guard-banner warn" role="status">
      <span>{vi.storage.continued(props.continuation.title)}</span>
      <button type="button" className="btn outline" onClick={() => props.onOpenThread?.(props.continuation?.id ?? "")}>{vi.storage.openContinued}</button>
    </div>}
  </div></div>
  {away && <button type="button" className="to-bottom" onClick={toBottom}>↓ Xuống cuối</button>}
  </div>;
}
