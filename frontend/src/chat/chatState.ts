import type { SkillMap } from "../shared/messageSkills";
import type { RunInfo } from "../shared/observability";
import type { MessageRow, QuestionPrompt, SwitchBannerInfo, ThreadSegment, ToolLogEntry, WorkerRunEntry } from "../api/types";

// biome-ignore format: Keep the typed state shape readable within the file line cap.
export const initialChat = {
  loading: false, messages: [] as MessageRow[], segments: [] as ThreadSegment[], activeRunId: null as string | null, streamingMsgId: null as string | null,
  toolsByMsg: {} as Record<string, ToolLogEntry[]>, thinkingByMsg: {} as Record<string, string>, questionsByMsg: {} as Record<string, QuestionPrompt>, banners: [] as SwitchBannerInfo[], workersByMsg: {} as Record<string, WorkerRunEntry[]>,
  modelByMsg: {} as Record<string, string>, streamError: "",
  runInfo: null as RunInfo | null, skillsByMsg: {} as SkillMap,
  lastDone: null as { due: boolean } | null, // lượt vừa xong khi đang mở chat; mở lại chat cũ thì null
  hasOlder: false, totalCount: 0, loadingOlder: false, olderFailed: false,
};
export type ChatState = typeof initialChat;
